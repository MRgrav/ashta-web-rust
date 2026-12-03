use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp};
use serde::Serializer;
use serde_json::{Value, json};

use crate::models::SchoolConfig;

fn serialize_event_date<S: Serializer>(value: &Option<Timestamp>, serializer: S) -> Result<S::Ok, S::Error> {
    match value {
        Some(ts) => serializer.serialize_some(&ts.format("%Y-%m-%d")),
        None => serializer.serialize_none(),
    }
}

#[model]
pub struct NewsEvent {
    #[key]
    pub uuid: Uuid,
    pub school_id: Uuid,
    pub title: String,
    pub content: Option<Value>,
    #[serde(serialize_with = "serialize_event_date")]
    pub event_date: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "school_id", owner_key = "uuid")]
    pub school: BelongsTo<SchoolConfig>,
}

#[factory(NewsEvent)]
pub struct NewsEventFactory;

impl NewsEventFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<NewsEvent> {
        create!(NewsEvent {
            school: SchoolConfig::factory(),
            title: fake.sentence(),
            content: Some(json!({ "body": fake.paragraph(), "files": [] })),
            event_date: Some(laravel::now()),
        })
    }
}
