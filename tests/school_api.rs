use app::models::{BasicPage, DynamicForm, ImageGallery, NewsEvent, Notice, PageVisit, SchoolConfig, Testimonial};
use laravel::db;
use laravel::model::create;
use laravel::str;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[laravel::test]
async fn school_endpoints_require_valid_tenant_uuid(app: Application) {
    app.get("/api/school/config")
        .await
        .assert_status(400)
        .assert_json_path("success", false);

    app.get("/api/school/config")
        .header("x-school-uuid", "invalid-uuid")
        .await
        .assert_status(400)
        .assert_json_path("success", false);

    app.get("/api/school/notices").await.assert_status(400);
}

#[laravel::test]
async fn school_config_hides_pocketbase_secrets_and_supports_header_and_query_tenant(
    app: Application,
) -> laravel::Result<()> {
    let school = create!(SchoolConfig {
        school_name: "Riverdale High",
        pb_url: Some("https://pb.internal.test".to_owned()),
        pb_collection: Some("school_files".to_owned()),
        pb_admin_email: Some("admin@internal.test".to_owned()),
        pb_admin_password: Some("super-secret-password".to_owned()),
    })
    .await?;

    app.get("/api/school/config")
        .header("x-school-uuid", school.uuid.to_string())
        .await
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("data.school_name", "Riverdale High")
        .assert_json_missing_path("data.pb_url")
        .assert_json_missing_path("data.pb_collection")
        .assert_json_missing_path("data.pb_admin_email")
        .assert_json_missing_path("data.pb_admin_password");

    app.get(format!("/api/school/config?school_uuid={}", school.uuid))
        .await
        .assert_ok()
        .assert_json_path("data.uuid", school.uuid.to_string());

    app.get(format!("/api/school/config?school_id={}", str::uuid()))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn site_visits_deduplicates_ips_for_24h_and_is_throttled(app: Application) -> laravel::Result<()> {
    let school = SchoolConfig::factory().create().await?;
    let school_id = school.uuid.to_string();

    // First visit from IP 1 increments counter to 1.
    app.get("/api/school/site-visits")
        .header("x-school-uuid", &school_id)
        .with_ip([198, 51, 100, 10])
        .await
        .assert_ok()
        .assert_json_path("count", 1)
        .assert_json_path("data.site_visits", 1);

    // Repeat visit from IP 1 within 24h stays at 1.
    app.get("/api/school/site-visits")
        .header("x-school-uuid", &school_id)
        .with_ip([198, 51, 100, 10])
        .await
        .assert_ok()
        .assert_json_path("count", 1);

    // Visit from IP 2 increments counter to 2.
    app.get("/api/school/site-visits")
        .header("x-school-uuid", &school_id)
        .with_ip([203, 0, 113, 20])
        .await
        .assert_ok()
        .assert_json_path("count", 2);

    // After 25 hours, IP 1 counts as a new visit.
    app.travel(25.hours());
    app.get("/api/school/site-visits")
        .header("x-school-uuid", &school_id)
        .with_ip([198, 51, 100, 10])
        .await
        .assert_ok()
        .assert_json_path("count", 3);

    let visits_count = PageVisit::query()
        .filter(PageVisit::school_id.eq(school.uuid))
        .count()
        .await?;
    assert_eq!(visits_count, 3);

    // Verify 60 req/min rate limit on a fresh IP.
    for _ in 0..60 {
        app.get("/api/school/site-visits")
            .header("x-school-uuid", &school_id)
            .with_ip([192, 0, 2, 55])
            .await
            .assert_ok();
    }
    app.get("/api/school/site-visits")
        .header("x-school-uuid", &school_id)
        .with_ip([192, 0, 2, 55])
        .await
        .assert_status(429);

    Ok(())
}

#[laravel::test]
async fn school_pages_supports_wildcard_slugs_and_isolates_tenants(app: Application) -> laravel::Result<()> {
    let school_a = SchoolConfig::factory().create().await?;
    let school_b = SchoolConfig::factory().create().await?;

    create!(BasicPage {
        school_id: school_a.uuid,
        slug: "academics/curriculum",
        heading: "Curriculum Overview",
    })
    .await?;

    app.get("/api/school/pages/academics/curriculum")
        .header("x-school-uuid", school_a.uuid.to_string())
        .await
        .assert_ok()
        .assert_json_path("data.heading", "Curriculum Overview");

    app.get("/api/school/pages/academics/curriculum")
        .header("x-school-uuid", school_b.uuid.to_string())
        .await
        .assert_not_found();

    app.get("/api/school/pages/academics/..%2Fsecret")
        .header("x-school-uuid", school_a.uuid.to_string())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn notices_filters_active_searches_title_and_json_body_and_clamps_limit(app: Application) -> laravel::Result<()> {
    let school_a = SchoolConfig::factory().create().await?;
    let school_b = SchoolConfig::factory().create().await?;

    create!(Notice {
        school_id: school_a.uuid,
        title: "Exam Schedule",
        content: Some(json!({ "body": "100% attendance mandatory", "files": [] })),
        is_active: true,
    })
    .await?;

    create!(Notice {
        school_id: school_a.uuid,
        title: "Science Fair",
        content: Some(json!({ "body": "Bring your robotics project", "files": [] })),
        is_active: true,
    })
    .await?;

    create!(Notice {
        school_id: school_a.uuid,
        title: "Inactive Draft Notice",
        content: Some(json!({ "body": "Exam draft", "files": [] })),
        is_active: false,
    })
    .await?;

    create!(Notice {
        school_id: school_b.uuid,
        title: "Other School Exam",
        content: Some(json!({ "body": "Other school", "files": [] })),
        is_active: true,
    })
    .await?;

    let header = school_a.uuid.to_string();

    // Only 2 active notices for school_a; limit=999 clamps to 50.
    app.get("/api/school/notices?limit=999")
        .header("x-school-uuid", &header)
        .await
        .assert_ok()
        .assert_json_path("data.total", 2)
        .assert_json_path("data.per_page", 50);

    // Search matches JSON content->body and treats '%' literally.
    app.get("/api/school/notices?search=100%25")
        .header("x-school-uuid", &header)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.data.0.title", "Exam Schedule");

    // Search matches title case-insensitively.
    app.get("/api/school/notices?search=robotics")
        .header("x-school-uuid", &header)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.data.0.title", "Science Fair");

    Ok(())
}

#[laravel::test]
async fn news_events_filters_upcoming_past_and_formats_event_date(app: Application) -> laravel::Result<()> {
    let school = SchoolConfig::factory().create().await?;
    let header = school.uuid.to_string();

    let future_ts = laravel::now().plus(5.days());
    let past_ts = laravel::now().minus(5.days());
    let expected_future_date = future_ts.format("%Y-%m-%d");

    create!(NewsEvent {
        school_id: school.uuid,
        title: "Future Annual Day",
        content: Some(json!({ "body": "Auditorium program" })),
        event_date: Some(future_ts),
    })
    .await?;

    create!(NewsEvent {
        school_id: school.uuid,
        title: "Past Sports Meet",
        content: Some(json!({ "body": "Track events" })),
        event_date: Some(past_ts),
    })
    .await?;

    app.get("/api/school/news-events?filter=upcoming")
        .header("x-school-uuid", &header)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.data.0.title", "Future Annual Day")
        .assert_json_path("data.data.0.event_date", expected_future_date);

    app.get("/api/school/news-events?filter=past")
        .header("x-school-uuid", &header)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.data.0.title", "Past Sports Meet");

    app.get("/api/school/news-events?search=Auditorium")
        .header("x-school-uuid", &header)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1);

    Ok(())
}

#[laravel::test]
async fn gallery_testimonials_and_form_schema_enforce_tenant_and_active_state(app: Application) -> laravel::Result<()> {
    let school_a = SchoolConfig::factory().create().await?;
    let school_b = SchoolConfig::factory().create().await?;
    let header_a = school_a.uuid.to_string();

    create!(ImageGallery {
        school_id: school_a.uuid,
        image_path: "https://cdn.example.com/lib.webp",
        image_alt: Some("Campus Library".to_owned()),
    })
    .await?;

    create!(ImageGallery {
        school_id: school_b.uuid,
        image_path: "https://cdn.example.com/other.webp",
        image_alt: Some("Other Campus".to_owned()),
    })
    .await?;

    create!(Testimonial {
        school_id: school_a.uuid,
        name: "Parent One",
        message: Some("Great school!".to_owned()),
        ratings: Some(5),
    })
    .await?;

    let school_a_uuid = school_a.uuid;
    let active_form = DynamicForm::factory()
        .state(move |form, _| form.school_id(school_a_uuid))
        .create()
        .await?;

    let inactive_form = DynamicForm::factory()
        .inactive()
        .state(move |form, _| form.school_id(school_a_uuid))
        .create()
        .await?;

    app.get("/api/school/gallery")
        .header("x-school-uuid", &header_a)
        .await
        .assert_ok()
        .assert_json_path("data.per_page", 12)
        .assert_json_path("data.total", 1)
        .assert_json_path("data.data.0.image_alt", "Campus Library");

    app.get("/api/school/testimonials")
        .header("x-school-uuid", &header_a)
        .await
        .assert_ok()
        .assert_json_path("data.per_page", 10)
        .assert_json_path("data.total", 1)
        .assert_json_path("data.data.0.name", "Parent One");

    app.get(format!("/api/school/forms/{}", active_form.uuid))
        .header("x-school-uuid", &header_a)
        .await
        .assert_ok()
        .assert_json_path("data.uuid", active_form.uuid.to_string());

    // Inactive form and cross-tenant lookup both return 404.
    app.get(format!("/api/school/forms/{}", inactive_form.uuid))
        .header("x-school-uuid", &header_a)
        .await
        .assert_not_found();

    app.get(format!("/api/school/forms/{}", active_form.uuid))
        .header("x-school-uuid", school_b.uuid.to_string())
        .await
        .assert_not_found();

    // Verify db cache hit on form schema.
    db::table("dynamic_forms").delete().await?;
    app.get(format!("/api/school/forms/{}", active_form.uuid))
        .header("x-school-uuid", &header_a)
        .await
        .assert_ok();

    Ok(())
}
