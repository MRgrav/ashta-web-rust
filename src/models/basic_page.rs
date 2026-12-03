use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::{Str, Uuid};
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::SchoolConfig;

#[model]
pub struct BasicPage {
    #[key]
    pub uuid: Uuid,
    pub school_id: Uuid,
    pub slug: String,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    pub keywords: Option<String>,
    pub heading: String,
    pub sub_heading: Option<String>,
    pub site_content: Option<Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "school_id", owner_key = "uuid")]
    pub school: BelongsTo<SchoolConfig>,
}

#[factory(BasicPage)]
pub struct BasicPageFactory;

impl BasicPageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<BasicPage> {
        let heading = fake.sentence();
        let slug = heading.slug();

        create!(BasicPage {
            school: SchoolConfig::factory(),
            slug,
            heading,
            site_content: Some(json!([])),
        })
    }
}
