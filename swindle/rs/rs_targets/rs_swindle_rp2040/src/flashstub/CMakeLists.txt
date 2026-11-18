cmake_minimum_required(VERSION 3.20)
project(rp2040_flashstub NONE)

include(${CMAKE_CURRENT_SOURCE_DIR}/../../../cmake/flashstub_helpers.cmake)

add_flashstub(rp2040_write
    TARGET       CORTEX_M0PLUS
    COMPILER     GCC
    OPT          -Os
    SOURCES      rp2040_write.c
    LDSCRIPT     rp2040_write.ld
    OBJCOPY_ARGS -j.text
    FLAGS        -g
    OUT_BIN      RP2040_WRITE_BIN
)

add_flashstub_rs(flashstub_rs
    CRATE   rs_swindle_rp2040
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../flashstub_write.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_rp2040/src/flashstub
    BINS    ${RP2040_WRITE_BIN}
    DEPENDS rp2040_write
)
