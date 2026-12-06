use cucumber::{given, then, when};
use xtask::Result;

use crate::{game_ui::Game, steps::GameWorld};

#[given("the browser rejects clipboard reads")]
async fn reject_clipboard_reads(world: &mut GameWorld) -> Result<()> {
    world.game().reject_clipboard_reads().await
}

#[when("I press Paste")]
async fn press_paste(world: &mut GameWorld) -> Result<()> {
    world.game().press_paste().await
}

#[then("the browser attempted to read the clipboard once")]
async fn see_clipboard_read(world: &mut GameWorld) -> Result<()> {
    world.game().wait_for_clipboard_read().await
}

#[then("I take a screenshot")]
async fn checkpoint(world: &mut GameWorld) -> Result<()> {
    world.game().capture_checkpoint().await
}
