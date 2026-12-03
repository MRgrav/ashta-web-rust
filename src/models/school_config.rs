use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::{BasicPage, DynamicForm, ImageGallery, NewsEvent, Notice, PageVisit, Testimonial};

#[model]
pub struct SchoolConfig {
    #[key]
    pub uuid: Uuid,
    pub school_name: String,
    pub logo_path: Option<String>,
    pub address: Option<String>,
    pub top_bar_message: Option<String>,
    pub top_bar_links: Option<Value>,
    pub header_sub_heading: Option<String>,
    pub header_nav: Option<Value>,
    pub social_links: Option<Value>,
    pub footer_logo: Option<String>,
    pub footer_message: Option<String>,
    pub footer_link_groups: Option<Value>,
    pub map_iframe: Option<String>,
    pub site_visits: Option<i64>,
    #[serde(skip)]
    pub pb_url: Option<String>,
    #[serde(skip)]
    pub pb_collection: Option<String>,
    #[serde(skip)]
    pub pb_admin_email: Option<String>,
    #[serde(skip)]
    pub pb_admin_password: Option<String>,
    #[default]
    pub flash_popup_active: bool,
    pub flash_popup_media_path: Option<String>,
    pub flash_popup_link: Option<String>,
    #[default]
    pub flash_popup_type: String,
    pub plan_details: Option<Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many(foreign_key = "school_id")]
    pub pages: HasMany<BasicPage>,
    #[has_many(foreign_key = "school_id")]
    pub notices: HasMany<Notice>,
    #[has_many(foreign_key = "school_id")]
    pub news_events: HasMany<NewsEvent>,
    #[has_many(foreign_key = "school_id")]
    pub gallery: HasMany<ImageGallery>,
    #[has_many(foreign_key = "school_id")]
    pub testimonials: HasMany<Testimonial>,
    #[has_many(foreign_key = "school_id")]
    pub dynamic_forms: HasMany<DynamicForm>,
    #[has_many(foreign_key = "school_id")]
    pub page_visits: HasMany<PageVisit>,
}

impl SchoolConfig {
    pub fn has_pocketbase(&self) -> bool {
        self.pb_url.as_deref().is_some_and(|v| !v.is_empty())
            && self.pb_collection.as_deref().is_some_and(|v| !v.is_empty())
            && self.pb_admin_email.as_deref().is_some_and(|v| !v.is_empty())
            && self.pb_admin_password.as_deref().is_some_and(|v| !v.is_empty())
    }
}

#[factory(SchoolConfig)]
pub struct SchoolConfigFactory;

impl SchoolConfigFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SchoolConfig> {
        create!(SchoolConfig {
            school_name: format!("{} Academy", fake.name()),
            site_visits: Some(0),
            plan_details: Some(json!({
                "max_users": 5,
                "features": ["notices", "news-events", "gallery", "pages", "dynamic-forms"]
            })),
        })
    }
}

pub type _BelongsToMarker = BelongsTo<SchoolConfig>;
