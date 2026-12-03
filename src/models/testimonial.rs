use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::SchoolConfig;

#[model]
pub struct Testimonial {
    #[key]
    pub uuid: Uuid,
    pub school_id: Uuid,
    pub profile_image: Option<String>,
    pub name: String,
    pub bio: Option<String>,
    pub message: Option<String>,
    pub ratings: Option<i16>,
    pub extra: Option<Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "school_id", owner_key = "uuid")]
    pub school: BelongsTo<SchoolConfig>,
}

#[factory(Testimonial)]
pub struct TestimonialFactory;

impl TestimonialFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Testimonial> {
        create!(Testimonial {
            school: SchoolConfig::factory(),
            name: fake.name(),
            bio: Some("Parent".to_owned()),
            message: Some(fake.paragraph()),
            ratings: Some(5),
            extra: Some(json!({})),
        })
    }
}
