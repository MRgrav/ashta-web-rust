use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("basic_pages", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("school_id")
                .references("school_configs")
                .column("uuid");
            table.string("slug");
            table.string("meta_title").nullable();
            table.string("meta_description").nullable();
            table.string("keywords").nullable();
            table.string("heading");
            table.string("sub_heading").nullable();
            table.jsonb("site_content").nullable();
            table.timestamps();

            table.unique(["school_id", "slug"]);
        })
        .await
}
