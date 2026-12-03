use app::models::{DynamicForm, DynamicFormResponse, SchoolConfig};
use app::services::pocketbase::decrypt_pb_password;
use laravel::crypt::{self, Cipher, Encrypter};
use laravel::http::Method;
use laravel::http::client::{self, Attachment};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn submitting_json_form_persists_sanitized_fields_and_rejects_invalid_input(
    app: Application,
) -> laravel::Result<()> {
    let school = SchoolConfig::factory().create().await?;
    let form = create!(DynamicForm {
        school_id: school.uuid,
        form_title: "Contact Form",
        form_content: json!([
            { "id": "full_name", "type": "text", "label": "Full Name", "required": true },
            { "id": "notes", "type": "textarea", "label": "Notes", "required": false }
        ]),
        is_active: true,
    })
    .await?;

    let url = format!("/api/school/forms/{}/submit", form.uuid);
    let school_header = school.uuid.to_string();

    // Missing responses object fails validation with 422.
    app.post(&url)
        .header("x-school-uuid", &school_header)
        .json(json!({}))
        .await
        .assert_status(422);

    // Valid submission strips unknown keys and persists declared schema values.
    let response = app
        .post(&url)
        .header("x-school-uuid", &school_header)
        .json(json!({
            "responses": {
                "full_name": "Ada Lovelace",
                "notes": "Interested in CS",
                "injected_admin_flag": true
            }
        }))
        .await;

    response.assert_created().assert_json_path("success", true);

    let payload: serde_json::Value = response.json();
    assert!(payload["data"]["uuid"].as_str().is_some());

    let saved = DynamicFormResponse::query()
        .filter(DynamicFormResponse::form_id.eq(form.uuid))
        .first()
        .await?
        .expect("form response saved");

    assert_eq!(saved.form_responses["full_name"], "Ada Lovelace");
    assert_eq!(saved.form_responses["notes"], "Interested in CS");
    assert!(saved.form_responses.get("injected_admin_flag").is_none());

    Ok(())
}

#[laravel::test]
async fn submitting_multipart_form_optimizes_image_to_webp_and_uploads_to_pocketbase(
    app: Application,
) -> laravel::Result<()> {
    let encrypted_pw = crypt::encrypt_string("pb-secret-pass")?;

    let school = create!(SchoolConfig {
        school_name: "Oakridge School",
        pb_url: Some("https://pb.example.test".to_owned()),
        pb_collection: Some("school_uploads".to_owned()),
        pb_admin_email: Some("admin@oakridge.test".to_owned()),
        pb_admin_password: Some(encrypted_pw),
    })
    .await?;

    let form = create!(DynamicForm {
        school_id: school.uuid,
        form_title: "Student Admission",
        form_content: json!([
            { "id": "student_name", "type": "text", "label": "Student Name", "required": true },
            { "id": "avatar", "type": "file", "label": "Student Photo", "required": true }
        ]),
        is_active: true,
    })
    .await?;

    let http = client::fake()
        .with(
            "pb.example.test/api/collections/_superusers/auth-with-password",
            json!({ "token": "pb-jwt-token" }),
        )
        .with(
            "pb.example.test/api/collections/school_uploads/records",
            json!({ "id": "pb_rec_123", "file": "avatar_hash.webp" }),
        )
        .prevent_stray_requests();

    app.post(format!("/api/school/forms/{}/submit", form.uuid))
        .header("x-school-uuid", school.uuid.to_string())
        .attach("responses[avatar]", Attachment::fake_image("avatar.png", 1800, 1000))
        .form([("responses[student_name]", "Grace Hopper")])
        .await
        .assert_created()
        .assert_json_path("success", true);

    http.assert_sent(|req| {
        req.method() == Method::POST
            && req.url() == "https://pb.example.test/api/collections/_superusers/auth-with-password"
            && req.data()["identity"] == "admin@oakridge.test"
            && req.data()["password"] == "pb-secret-pass"
    });

    http.assert_sent(|req| {
        req.method() == Method::POST
            && req.url() == "https://pb.example.test/api/collections/school_uploads/records"
            && req.has_header("authorization", "Bearer pb-jwt-token")
            && req.has_file("file", "avatar.webp")
            && req.data()["context"] == "form-submissions"
            && req
                .files()
                .iter()
                .any(|f| f.name() == "file" && f.contents().starts_with(b"RIFF") && &f.contents()[8..12] == b"WEBP")
    });

    let saved = DynamicFormResponse::query()
        .filter(DynamicFormResponse::form_id.eq(form.uuid))
        .first()
        .await?
        .expect("saved multipart response");

    assert_eq!(saved.form_responses["student_name"], "Grace Hopper");
    assert_eq!(
        saved.form_responses["avatar"]["url"],
        "https://pb.example.test/api/files/school_uploads/pb_rec_123/avatar_hash.webp"
    );
    assert_eq!(saved.form_responses["avatar"]["pb_record_id"], "pb_rec_123");
    assert_eq!(saved.form_responses["avatar"]["name"], "avatar.webp");

    Ok(())
}

#[laravel::test]
async fn form_submission_blocks_dangerous_or_spoofed_files_and_enforces_rate_limit(
    app: Application,
) -> laravel::Result<()> {
    let school = SchoolConfig::factory().create().await?;
    let form = create!(DynamicForm {
        school_id: school.uuid,
        form_title: "Document Upload",
        form_content: json!([
            { "id": "doc", "type": "file", "label": "Document", "required": true }
        ]),
        is_active: true,
    })
    .await?;

    let url = format!("/api/school/forms/{}/submit", form.uuid);
    let school_header = school.uuid.to_string();

    // Missing required file returns 422.
    let missing_file_res = app
        .post(&url)
        .header("x-school-uuid", &school_header)
        .json(json!({ "responses": {} }))
        .await;
    missing_file_res.assert_status(422);
    let missing_json: serde_json::Value = missing_file_res.json();
    assert_eq!(
        missing_json["errors"]["responses.doc"][0],
        "The Document file is required."
    );

    // Dangerous extension (.php) is rejected with 422.
    app.post(&url)
        .header("x-school-uuid", &school_header)
        .attach(
            "responses[doc]",
            Attachment::from_data(b"<?php echo 1; ?>".to_vec(), "shell.php"),
        )
        .await
        .assert_status(422);

    // Spoofed extension (.png extension with text/php bytes) is rejected with 422.
    app.post(&url)
        .header("x-school-uuid", &school_header)
        .attach(
            "responses[doc]",
            Attachment::from_data(b"<?php echo 1; ?>".to_vec(), "fake.png"),
        )
        .await
        .assert_status(422);

    // Enforce 15 submissions per minute rate limit.
    let form_optional = create!(DynamicForm {
        school_id: school.uuid,
        form_title: "Rate Limit Test",
        form_content: json!([
            { "id": "msg", "type": "text", "label": "Message", "required": true }
        ]),
        is_active: true,
    })
    .await?;

    let rate_url = format!("/api/school/forms/{}/submit", form_optional.uuid);
    for _ in 0..15 {
        app.post(&rate_url)
            .header("x-school-uuid", &school_header)
            .with_ip([198, 51, 100, 99])
            .json(json!({ "responses": { "msg": "hi" } }))
            .await
            .assert_created();
    }

    app.post(&rate_url)
        .header("x-school-uuid", &school_header)
        .with_ip([198, 51, 100, 99])
        .json(json!({ "responses": { "msg": "hi" } }))
        .await
        .assert_status(429);

    Ok(())
}

#[laravel::test]
async fn decrypt_pb_password_supports_legacy_php_key_and_plaintext_fallback(_app: Application) {
    let legacy_key = Encrypter::generate_key(Cipher::Aes256Cbc);
    let legacy_encrypter = Encrypter::new(&legacy_key, Cipher::Aes256Cbc).unwrap();
    let payload = legacy_encrypter.encrypt_string("pb-legacy-secret").unwrap();

    assert_eq!(
        decrypt_pb_password(&payload, Some(&legacy_key)).as_deref(),
        Some("pb-legacy-secret")
    );

    // Undecryptable Laravel payload must NOT be passed through as plaintext.
    assert_eq!(decrypt_pb_password(&payload, Some("wrong-key")), None);

    // Plaintext legacy database entries still work cleanly.
    assert_eq!(
        decrypt_pb_password("plain-password", None).as_deref(),
        Some("plain-password")
    );
}
