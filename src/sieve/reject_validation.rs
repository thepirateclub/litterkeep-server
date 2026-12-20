//! Script-wide ограничения RFC 5429 reject/ereject.

use super::super::ast::{Action, Command};

/// Запрещает более одного reject и совместное использование с vacation.
pub(super) fn rules(items: &[Command]) -> Result<(), &'static str> {
    let mut rejects = 0_usize;
    let mut vacations = 0_usize;
    visit(items, &mut rejects, &mut vacations);
    if rejects > 1 {
        return Err("reject may appear only once per script");
    }
    if rejects > 0 && vacations > 0 {
        return Err("reject is incompatible with vacation");
    }
    Ok(())
}

fn visit(items: &[Command], rejects: &mut usize, vacations: &mut usize) {
    for command in items {
        match command {
            Command::Action(Action::Reject(_) | Action::Ereject(_)) => {
                *rejects = rejects.saturating_add(1);
            }
            Command::Action(Action::Vacation(_)) => {
                *vacations = vacations.saturating_add(1);
            }
            Command::Action(_) => {}
            Command::If {
                then_commands,
                else_commands,
                ..
            } => {
                visit(then_commands, rejects, vacations);
                visit(else_commands, rejects, vacations);
            }
        }
    }
}
