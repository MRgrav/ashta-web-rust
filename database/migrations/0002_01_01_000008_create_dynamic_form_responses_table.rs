use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dynamic_form_responses", |table| {
            table.uuid("uuid").primary();
            table
                .foreign_uuid("school_id")
                .references("school_configs")
                .column("uuid");
            table.foreign_uuid("form_id").references("dynamic_forms").column("uuid");
            table.jsonb("form_responses");
            table.timestamps();
        })
        .await
}
