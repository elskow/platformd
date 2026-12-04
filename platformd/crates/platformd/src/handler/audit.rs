use crate::handler::Ctx;
use crate::handler::Guarded;

pub(crate) fn page(ctx: &Ctx<'_>) -> Guarded {
    let _owner = ctx.session()?;
    Ok(crate::handler::spa_shell())
}
