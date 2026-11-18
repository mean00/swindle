cmake_minimum_required(VERSION 3.20)
project(ch32vxx_flashstub NONE)

get_filename_component(swindle "${CMAKE_CURRENT_SOURCE_DIR}/../../../../../" ABSOLUTE)
include(${CMAKE_CURRENT_SOURCE_DIR}/../../cmake/flashstub_helpers.cmake)

set(_ch32_includes
    ${FLASHSTUB_RISCV_CLANG_SYSROOT}/include
    ${CMAKE_CURRENT_SOURCE_DIR}/../../include
    ${swindle}/swindle/include
    ${swindle}/esprit
    ${swindle}/esprit/embedded_printf
)

set(_ch32_defines
    LN_MCU=LN_MCU_CH32V3x
    LN_ARCH=LN_ARCH_RISCV
)

set(_ch32_flags
    -Werror=return-type
    -fsigned-char
    -ffunction-sections
    -fdata-sections
    -fno-common
)

add_flashstub(ch32v3x_write
    TARGET   RV32IMAC
    COMPILER CLANG
    OPT      -O2
    SOURCES  ch32v3x_write.c
    DEPENDS  ch32v3x.h
    INCLUDES ${_ch32_includes}
    DEFINES  ${_ch32_defines}
    FLAGS    ${_ch32_flags}
    OUT_BIN  CH32V3X_WRITE_BIN
)

add_flashstub(ch32v3x_erase
    TARGET   RV32IMAC
    COMPILER CLANG
    OPT      -O2
    SOURCES  ch32v3x_erase.c
    DEPENDS  ch32v3x.h
    INCLUDES ${_ch32_includes}
    DEFINES  ${_ch32_defines}
    FLAGS    ${_ch32_flags}
    OUT_BIN  CH32V3X_ERASE_BIN
)

add_flashstub(ch32v3x_crc32
    TARGET   RV32IMAC
    COMPILER CLANG
    OPT      -O2
    SOURCES  ch32v3x_crc32.c
    DEPENDS  ch32v3x.h
    INCLUDES ${_ch32_includes}
    DEFINES  ${_ch32_defines}
    FLAGS    ${_ch32_flags}
    OUT_BIN  CH32V3X_CRC32_BIN
)

# CH32V205: buffer-based FPEC (see ch32v205_write.h). Its erase and program sequences differ
# from the chapter 32 parts: PER/FTER/BER64 modes plus the 256-byte page buffer, and both
# run on the core because the DM cannot reliably read the FPEC status back.
add_flashstub(ch32v205_write
    TARGET   RV32IMAC
    COMPILER CLANG
    OPT      -O2
    SOURCES  ch32v205_write.c
    DEPENDS  ch32v205_write.h
    INCLUDES ${_ch32_includes}
    DEFINES  ${_ch32_defines}
    FLAGS    ${_ch32_flags}
    OUT_BIN  CH32V205_WRITE_BIN
)

add_flashstub(ch32v205_erase
    TARGET   RV32IMAC
    COMPILER CLANG
    OPT      -O2
    SOURCES  ch32v205_erase.c
    DEPENDS  ch32v205_write.h
    INCLUDES ${_ch32_includes}
    DEFINES  ${_ch32_defines}
    FLAGS    ${_ch32_flags}
    OUT_BIN  CH32V205_ERASE_BIN
)

add_flashstub_rs(flashstub_rs
    CRATE   rs_swindle_ch32v123xx
    OUT     ${CMAKE_CURRENT_SOURCE_DIR}/../src/flashstub.rs
    REGEN   swindle/rs/rs_targets/rs_swindle_ch32v123xx/flashstub
    BINS    ${CH32V3X_ERASE_BIN} ${CH32V3X_WRITE_BIN} ${CH32V3X_CRC32_BIN} ${CH32V205_WRITE_BIN} ${CH32V205_ERASE_BIN}
    DEPENDS ch32v3x_erase ch32v3x_write ch32v3x_crc32 ch32v205_write ch32v205_erase
)
