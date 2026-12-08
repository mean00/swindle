cmake_minimum_required(VERSION 3.20)
project(stm32f1_flashstub NONE)

include(${CMAKE_CURRENT_SOURCE_DIR}/../../../cmake/flashstub_helpers.cmake)

# Only GCC can build these stubs: the functions are `naked` and contain C statements.
add_flashstub(stm32f1_write
    TARGET   CORTEX_M3
    COMPILER GCC
    OPT      -O2
    COMPILE_ONLY
    SOURCES  fpec_write.c
    DEPENDS  stub.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}/../../../include
    DEFINES  FPEC_WRITE_WIDTH=2
    FLAGS    -g
    OUT_BIN  STM32F1_WRITE_BIN
)

add_flashstub(gd32_write
    TARGET   CORTEX_M3
    COMPILER GCC
    OPT      -O2
    COMPILE_ONLY
    SOURCES  fpec_write.c
    DEPENDS  stub.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}/../../../include
    DEFINES  FPEC_WRITE_WIDTH=4
    FLAGS    -g
    OUT_BIN  GD32_WRITE_BIN
)

add_flashstub(ch32f1_write
    TARGET   CORTEX_M3
    COMPILER GCC
    OPT      -O2
    COMPILE_ONLY
    SOURCES  ch32f1_write.c
    DEPENDS  stub.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}/../../../include
    FLAGS    -g
    OUT_BIN  CH32F1_WRITE_BIN
)

add_flashstub(gd32_crc32
    TARGET   CORTEX_M3
    COMPILER GCC
    OPT      -O2
    COMPILE_ONLY
    SOURCES  gd32_crc32.c
    DEPENDS  stub.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}/../../../include
    FLAGS    -g
    OUT_BIN  GD32_CRC32_BIN
)

add_flashstub_rs(flashstub_write16_rs
    CRATE   rs_swindle_stm32f1
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../flashstub_write16.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_stm32f1/src/flashstub
    BINS    ${STM32F1_WRITE_BIN}
    DEPENDS stm32f1_write
)

add_flashstub_rs(flashstub_write32_rs
    CRATE   rs_swindle_stm32f1
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../flashstub_write32.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_stm32f1/src/flashstub
    BINS    ${GD32_WRITE_BIN}
    DEPENDS gd32_write
)

add_flashstub_rs(flashstub_crc32_rs
    CRATE   rs_swindle_stm32f1
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../flashstub_crc32.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_stm32f1/src/flashstub
    BINS    ${GD32_CRC32_BIN}
    DEPENDS gd32_crc32
)

add_flashstub_rs(flashstub_ch32f1_write_rs
    CRATE   rs_swindle_stm32f1
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../flashstub_ch32f1_write.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_stm32f1/src/flashstub
    BINS    ${CH32F1_WRITE_BIN}
    DEPENDS ch32f1_write
)

add_custom_target(flashstub_rs ALL
    DEPENDS flashstub_write16_rs flashstub_write32_rs flashstub_ch32f1_write_rs flashstub_crc32_rs
)
