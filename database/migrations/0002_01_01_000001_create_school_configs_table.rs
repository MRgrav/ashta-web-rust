use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("school_configs", |table| {
            table.uuid("uuid").primary();
            table.string("school_name").length(63);
            table.string("logo_path").nullable();
            table.string("address").nullable();
            table.string("top_bar_message").nullable();
            table.jsonb("top_bar_links").nullable();
            table.string("header_sub_heading").nullable();
            table.jsonb("header_nav").nullable();
            table.jsonb("social_links").nullable();
            table.string("footer_logo").nullable();
            table.text("footer_message").nullable();
            table.jsonb("footer_link_groups").nullable();
            table.text("map_iframe").nullable();
            table.big_integer("site_visits").unsigned().nullable();
            table.string("pb_url").nullable();
            table.string("pb_collection").nullable();
            table.string("pb_admin_email").nullable();
            table.text("pb_admin_password").nullable();
            table.boolean("flash_popup_active").default(false);
            table.string("flash_popup_media_path").nullable();
            table.string("flash_popup_link").nullable();
            table.string("flash_popup_type").default("image");
            table.jsonb("plan_details").nullable();
            table.timestamps();
        })
        .await
}
