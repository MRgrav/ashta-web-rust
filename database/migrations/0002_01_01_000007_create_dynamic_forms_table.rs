use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dynamic_forms", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("school_id")
                .references("school_configs")
                .column("uuid");
            table.string("form_title");
            table.text("form_description").nullable();
            table.jsonb("form_content");
            table.boolean("is_active").default(true);
            table.date("valid_till").nullable();
            table.timestamps();
        })
        .await
}
