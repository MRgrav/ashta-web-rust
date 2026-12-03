use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::SchoolConfig;

#[model]
pub struct Notice {
    #[key]
    pub uuid: Uuid,
    pub school_id: Uuid,
    pub title: String,
    pub content: Option<Value>,
    #[default]
    pub is_active: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "school_id", owner_key = "uuid")]
    pub school: BelongsTo<SchoolConfig>,
}

#[factory(Notice)]
pub struct NoticeFactory;

impl NoticeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Notice> {
        create!(Notice {
            school: SchoolConfig::factory(),
            title: fake.sentence(),
            content: Some(json!({ "body": fake.paragraph(), "files": [] })),
            is_active: true,
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|notice, _| notice.is_active(false))
    }
}
