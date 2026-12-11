use redb::TableDefinition;

use crate::{
    infra::{
        DbError,
        db::{read_value, write_value},
    },
    settings::UserSettings,
};

const SETTINGS_TABLE: TableDefinition<u64, &str> = TableDefinition::new("settings");

pub struct SettingsRepo;

impl SettingsRepo {
    pub fn get() -> Result<UserSettings, DbError> {
        Ok(read_value(SETTINGS_TABLE)?.unwrap_or_default())
    }

    pub fn update(settings: &UserSettings) -> Result<(), DbError> {
        write_value(SETTINGS_TABLE, settings)
    }
}
