use app::models::{BasicPage, DemoForm, SchoolConfig};
use laravel::db;
use laravel::model::create;
use laravel::str;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn hey_health_and_up_endpoints_respond_and_carry_security_headers(app: Application) {
    app.get("/api/hey")
        .await
        .assert_ok()
        .assert_json(json!({ "mes": "hello" }))
        .assert_header("x-frame-options", "DENY")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("referrer-policy", "no-referrer")
        .assert_header("permissions-policy", "camera=(), microphone=(), geolocation=()");

    app.get("/api/health")
        .await
        .assert_ok()
        .assert_json(json!({ "message": "hello", "status": "200" }));

    app.get("/up").await.assert_ok();
}

#[laravel::test]
async fn legacy_page_endpoint_validates_scopes_by_school_and_caches(app: Application) -> laravel::Result<()> {
    let school_a = SchoolConfig::factory().create().await?;
    let school_b = SchoolConfig::factory().create().await?;

    let page = create!(BasicPage {
        school_id: school_a.uuid,
        slug: "about-us",
        heading: "About Us",
        site_content: Some(json!([{ "type": "text", "value": "Welcome" }])),
    })
    .await?;

    // Missing required query params returns 400.
    app.get("/api/page").await.assert_status(400);

    // Cross-school lookup returns 404.
    app.get(format!("/api/page?slug=about-us&school_id={}", school_b.uuid))
        .await
        .assert_not_found();

    // First lookup populates cache and returns the page.
    let url = format!("/api/page?slug=about-us&school_id={}", school_a.uuid);
    app.get(&url)
        .await
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("data.uuid", page.uuid.to_string())
        .assert_json_path("data.heading", "About Us");

    // Delete underlying row to verify subsequent request hits cache.
    db::table("basic_pages").delete().await?;

    app.get(&url)
        .await
        .assert_ok()
        .assert_json_path("data.uuid", page.uuid.to_string());

    Ok(())
}

#[laravel::test]
async fn formix_endpoint_returns_demo_form_or_not_found(app: Application) -> laravel::Result<()> {
    let form = create!(DemoForm {
        form_title: "Admission Inquiry",
        form_content: json!([{ "id": "name", "type": "text", "label": "Name" }]),
        is_active: true,
    })
    .await?;

    app.get(format!("/api/formix/{}", form.uuid))
        .await
        .assert_ok()
        .assert_json_path("form.uuid", form.uuid.to_string())
        .assert_json_path("form.form_title", "Admission Inquiry");

    app.get(format!("/api/formix/{}", str::uuid())).await.assert_not_found();

    app.get("/api/formix/not-a-uuid").await.assert_not_found();

    Ok(())
}
