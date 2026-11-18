cmake_minimum_required(VERSION 3.20)
project(rp2350_flashstub NONE)

include(${CMAKE_CURRENT_SOURCE_DIR}/../../cmake/flashstub_helpers.cmake)

add_flashstub(rp2350_write_arm
    TARGET   CORTEX_M33
    COMPILER CLANG
    OPT      -Oz
    SOURCES  rp2350_write.c start_arm.S
    DEPENDS  rp2350_qmi.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}
    LDSCRIPT rp2350_arm.ld
    OUT_BIN  ARM_BIN
)

add_flashstub(rp2350_write_riscv
    TARGET   RV32IMAC
    COMPILER CLANG
    OPT      -Os
    SOURCES  rp2350_write.c start_riscv.S
    DEPENDS  rp2350_qmi.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}
    LDSCRIPT rp2350_riscv.ld
    OUT_BIN  RISCV_BIN
)

add_flashstub(rp2350_crc32_arm
    TARGET   CORTEX_M33
    COMPILER CLANG
    OPT      -Oz
    SOURCES  rp2350_crc32.c start_crc32_arm.S
    DEPENDS  rp2350_dma.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}
    LDSCRIPT rp2350_arm.ld
    OUT_BIN  ARM_CRC_BIN
)

add_flashstub(rp2350_crc32_riscv
    TARGET   RV32IMAC
    COMPILER CLANG
    OPT      -Os
    SOURCES  rp2350_crc32.c start_crc32_riscv.S
    DEPENDS  rp2350_dma.h
    INCLUDES ${CMAKE_CURRENT_SOURCE_DIR}
    LDSCRIPT rp2350_riscv.ld
    OUT_BIN  RISCV_CRC_BIN
)

add_flashstub_rs(flashstub_rs
    CRATE   rs_swindle_rp2350_common
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../src/flashstub.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_rp2350_common/flashstub
    BINS    ${ARM_BIN} ${RISCV_BIN} ${ARM_CRC_BIN} ${RISCV_CRC_BIN}
    DEPENDS rp2350_write_arm rp2350_write_riscv rp2350_crc32_arm rp2350_crc32_riscv
)
