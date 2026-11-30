pub mod apps;
pub mod auth_form;
pub mod backups;
pub mod dashboard;
pub mod deploy;
pub mod pages;
pub mod palette;
pub mod registries;
pub mod users;

pub use apps::{list_groups, AppFormPage, AppGroup, AppListRow, AppsPage};
pub use auth_form::{AlternateLink, AuthForm};
pub use backups::{BackupRow, BackupsPage};
pub use dashboard::{summarise, Chart, Dashboard, Nav, Summary, WorkloadRow, REFRESH_SECS};
pub use deploy::{DeployWizardPage, PresetOption, WizardMember};
pub use pages::{AuditPage, AuditRow, ConfirmPage, ErrorPage, NotFoundPage};
pub use palette::{PaletteRow, PaletteRows};
pub use registries::RegistriesPage;
pub use users::UsersPage;
