use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::SchoolConfig;

#[model]
pub struct ImageGallery {
    #[key]
    pub uuid: Uuid,
    pub school_id: Uuid,
    pub image_path: String,
    pub image_alt: Option<String>,
    pub remarks: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "school_id", owner_key = "uuid")]
    pub school: BelongsTo<SchoolConfig>,
}

#[factory(ImageGallery)]
pub struct ImageGalleryFactory;

impl ImageGalleryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ImageGallery> {
        create!(ImageGallery {
            school: SchoolConfig::factory(),
            image_path: "https://example.com/gallery/photo.webp".to_owned(),
            image_alt: Some(fake.sentence()),
        })
    }
}
