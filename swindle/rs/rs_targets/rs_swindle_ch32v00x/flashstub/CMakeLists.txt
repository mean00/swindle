cmake_minimum_required(VERSION 3.20)
project(ch32v00x_flashstub NONE)

include(${CMAKE_CURRENT_SOURCE_DIR}/../../cmake/flashstub_helpers.cmake)

add_flashstub(ch32v0x_write
    TARGET   RV32EC
    COMPILER GCC
    OPT      -O3
    COMPILE_ONLY
    SOURCES  ch32v0x_write.c
    DEPENDS  ch32v0x_write.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}/../../include
    FLAGS    -fomit-frame-pointer -g
    OUT_BIN  CH32V0X_WRITE_BIN
)

add_flashstub_rs(flashstub_rs
    CRATE   rs_swindle_ch32v00x
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../src/flashstub.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_ch32v00x/flashstub
    BINS    ${CH32V0X_WRITE_BIN}
    DEPENDS ch32v0x_write
)
