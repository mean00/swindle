cmake_minimum_required(VERSION 3.20)
project(rp_common_flashstub NONE)

include(${CMAKE_CURRENT_SOURCE_DIR}/../../../cmake/flashstub_helpers.cmake)

add_flashstub(rp2040_crc32
    TARGET   CORTEX_M0PLUS
    COMPILER GCC
    OPT      -Os
    COMPILE_ONLY
    SOURCES  rp2040_crc32.c
    DEPENDS  stub.h rp_dmax.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR} ${CMAKE_CURRENT_SOURCE_DIR}/../../../include
    FLAGS    -g
    OUT_BIN  RP2040_CRC32_BIN
)

add_flashstub_rs(flashstub_rs
    CRATE   rs_swindle_rp_common
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../flashstub_crc32.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_rp_common/src/flashstub
    BINS    ${RP2040_CRC32_BIN}
    DEPENDS rp2040_crc32
)
