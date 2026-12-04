use crate::auth::account::Role;
use crate::handler::routing::{Ctx, Method, Pattern, Route};
use crate::handler::Guarded;

pub(crate) fn page(ctx: &Ctx<'_>) -> Guarded {
    let _owner = ctx.session()?;
    Ok(crate::handler::spa_shell())
}

pub(crate) fn routes() -> Vec<Route> {
    vec![Route::page(
        Method::Get,
        Pattern::exact("/admin/audit"),
        Role::Owner,
        page,
    )]
}
