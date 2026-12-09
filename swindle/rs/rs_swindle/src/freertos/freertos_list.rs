//! FreeRTOS Linked List Parsing
//!
//! Provides utilities to traverse FreeRTOS internal doubly linked lists
//! (e.g., ready lists, delayed lists, suspended lists) directly from target memory.
//! Reference: <https://aosabook.org/en/v2/freertos.html>

use crate::bmp::bmp_read_mem32;
use crate::freertos::freertos_symbols::{FreeRTOSDebugOffsets, get_symbols};
setup_log!(false);
crate::gdb_print_init!();
//use crate::bmplog;

/// Default hardcoded list offsets used as fallback if `freeRTOSDebug` is missing.
const FALLBACK_LIST_OFFSETS: FreeRTOSDebugOffsets = FreeRTOSDebugOffsets {
    magic: 0,
    list_size: 0,
    offset_list_item_next: 4,
    offset_list_item_owner: 12,
    offset_list_number_of_item: 0,
    offset_list_index: 4,
    nb_of_priorities: 16,
    layout_type: 0,
    max_task_name_len: 16,
    offset_task_name: 52,
    offset_task_num: 68,
};

/// Retrieves the current `FreeRTOSDebugOffsets` to locate list node pointers.
fn get_list_offsets() -> FreeRTOSDebugOffsets {
    get_symbols().debug_offsets.unwrap_or(FALLBACK_LIST_OFFSETS)
}

/// Crawls a FreeRTOS `List_t` starting at `address` and returns the TCB pointers.
///
/// Skips the `xListEnd` marker node and collects exactly `NumberOfItems` TCBs.
/// The result is a `heapless::Vec` on the caller's stack: this runs on every
/// thread query (the TCB cache is invalidated on each resume), so it must not
/// allocate. `count > 20` is already rejected as garbage below, and the vector
/// Walk a FreeRTOS `List_t` in target memory and pass each discovered TCB address to
/// `on_tcb`, stopping after `count` real items (skipping the `xListEnd` sentinel).
pub fn freertos_crawl_list(address: u32, mut on_tcb: impl FnMut(u32)) {
    let off = get_list_offsets();
    let mut list_header: [u32; 5] = [0, 0, 0, 0, 0];

    // Read the list head
    //  0 #of items
    //  1 *pIndex = last item
    //listEnd
    //  2 item value (ffff)
    //  3 *pxNext = start of list <= beignning of the list
    //  4 *previous
    //  5 *owner
    //  6 *container
    if !bmp_read_mem32(address, &mut list_header) {
        bmplog!("Fail to parse list at address 0x{:x}\n", address);
        return;
    }
    let count = list_header[off.offset_list_number_of_item as usize / 4];

    if count > 20
    // if it's unresonnable it's garbage
    {
        bmplog!("Unreasonnably large list\n");
        return;
    }

    let mut next = list_header[off.offset_list_index as usize / 4];

    let mut items: [u32; 5] = [0, 0, 0, 0, 0];

    // The list is circular with an end marker (xListEnd) that has
    // xItemValue == portMAX_DELAY (0xFFFFFFFF). We must skip it.
    // We iterate until we've collected `count` real items, or up to
    // `count + 1` iterations to account for starting at xListEnd.
    const PORT_MAX_DELAY: u32 = 0xFFFFFFFF;
    let mut checked: u32 = 0;

    for _i in 0..=(count + 1) {
        if checked >= count {
            break;
        }
        // Read item
        // 0 number
        // 1 *next
        // 2 *previous
        // 3 *owner <- tcb
        // 4 *container
        if !bmp_read_mem32(next, &mut items) {
            bmplog!("Fail to parse list at address 0x{:x}\n", next);
            return;
        }
        next = items[off.offset_list_item_next as usize / 4];
        // Skip the end marker (xListEnd) — it has no valid owner
        if items[0] == PORT_MAX_DELAY {
            continue;
        }
        checked += 1;
        let tcb = items[off.offset_list_item_owner as usize / 4];
        on_tcb(tcb);
    }
}
// EOF
