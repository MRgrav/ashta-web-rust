use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

use crate::models::SchoolConfig;

#[model]
pub struct DynamicForm {
    #[key]
    pub uuid: Uuid,
    pub school_id: Uuid,
    pub form_title: String,
    pub form_description: Option<String>,
    pub form_content: Value,
    #[default]
    pub is_active: bool,
    pub valid_till: Option<civil::Date>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "school_id", owner_key = "uuid")]
    pub school: BelongsTo<SchoolConfig>,
    #[has_many(foreign_key = "form_id")]
    pub responses: HasMany<DynamicFormResponse>,
}

#[model]
pub struct DynamicFormResponse {
    #[key]
    pub uuid: Uuid,
    pub school_id: Uuid,
    pub form_id: Uuid,
    pub form_responses: Value,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "school_id", owner_key = "uuid")]
    pub school: BelongsTo<SchoolConfig>,
    #[belongs_to(foreign_key = "form_id", owner_key = "uuid")]
    pub form: BelongsTo<DynamicForm>,
}

#[factory(DynamicForm)]
pub struct DynamicFormFactory;

impl DynamicFormFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<DynamicForm> {
        create!(DynamicForm {
            school: SchoolConfig::factory(),
            form_title: fake.sentence(),
            form_content: json!([
                {
                    "id": "full_name",
                    "type": "text",
                    "label": "Full Name",
                    "required": true
                }
            ]),
            is_active: true,
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|form, _| form.is_active(false))
    }
}
