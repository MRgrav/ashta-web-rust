use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("8_demo_forms", |table| {
            table.uuid("uuid").primary();
            table.uuid("school_id").nullable();
            table.string("form_title");
            table.jsonb("form_content");
            table.boolean("is_active").default(true);
            table.string("form_for").nullable();
            table.timestamps();
        })
        .await
}
