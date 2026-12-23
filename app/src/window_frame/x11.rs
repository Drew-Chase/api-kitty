use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt};

use super::SupportedButtons;

const MAX_ATOMS: u32 = 1024;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_SUPPORTED,
        _NET_WM_ACTION_MINIMIZE,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
    }
}

pub fn supported_buttons() -> Option<SupportedButtons> {
    let found = ask();
    if let Err(error) = &found {
        tracing::debug!("the window manager did not say what it supports: {error}");
    }
    found.ok().flatten()
}

fn ask() -> anyhow::Result<Option<SupportedButtons>> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let atoms = Atoms::new(&connection)?.reply()?;
    let reply = connection
        .get_property(false, root, atoms._NET_SUPPORTED, AtomEnum::ATOM, 0, MAX_ATOMS)?
        .reply()?;
    let listed = reply.value32().map(Iterator::collect::<Vec<_>>);
    Ok(listed.map(|listed| buttons_in(&listed, &atoms)))
}

fn buttons_in(listed: &[Atom], atoms: &Atoms) -> SupportedButtons {
    let lists = |atom| listed.contains(&atom);
    SupportedButtons {
        minimize: lists(atoms._NET_WM_ACTION_MINIMIZE),
        maximize: lists(atoms._NET_WM_STATE_MAXIMIZED_HORZ) && lists(atoms._NET_WM_STATE_MAXIMIZED_VERT),
    }
}

#[cfg(test)]
#[path = "../../tests/window_frame/x11.rs"]
mod tests;
