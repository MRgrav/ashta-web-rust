use laravel::model::{BelongsTo, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::SchoolConfig;

#[model]
pub struct PageVisit {
    #[key]
    pub uuid: Uuid,
    pub school_id: Uuid,
    pub ip_address: String,
    pub ext: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "school_id", owner_key = "uuid")]
    pub school: BelongsTo<SchoolConfig>,
}
