use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Value, json};

#[model(table = "8_demo_forms")]
pub struct DemoForm {
    #[key]
    pub uuid: Uuid,
    pub school_id: Option<Uuid>,
    pub form_title: String,
    pub form_content: Value,
    #[default]
    pub is_active: bool,
    pub form_for: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[factory(DemoForm)]
pub struct DemoFormFactory;

impl DemoFormFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<DemoForm> {
        create!(DemoForm {
            form_title: fake.sentence(),
            form_content: json!([]),
            is_active: true,
        })
    }
}
