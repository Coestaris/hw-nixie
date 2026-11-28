//! Static test indication for the Rev2 display.

use embassy_time::Timer;
use crate::{
    bsp::nixie_rev2::Board,
    tube::{Cathode, Tube},
};

/// Light the digit 8 on N4 continuously.
pub fn show_indicator(board: &mut Board, tube: Tube, cathode: Cathode) {
    board.clear_cathodes();
    board.set_cathode(cathode, true);
    board.set_anode(tube, true);
}

pub async fn refresh(board: &mut Board, cathodes: [Cathode; 4]) {
    let [_, _, n3, n4] = cathodes;
    board.clear_cathodes();

    for (tube, cathode) in [(Tube::N3, n3), (Tube::N4, n4)] {
        // Give the previous tube time to extinguish before enabling the next one.
        Timer::after_micros(50).await;
        board.set_cathode(cathode, true);
        board.set_anode(tube, true);
        Timer::after_millis(3).await;
        board.set_anode(tube, false);
        board.set_cathode(cathode, false);
    }
}
