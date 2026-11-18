#
# Common ARM / RISC-V flashstub build helpers for swindle/rs/rs_targets/*/flashstub.
#
# Designed to be included from `project(<name> NONE)` CMakeLists so a single
# CMake build can compile both ARM and RISC-V stubs (with either Clang or GCC)
# without CMake's single-compiler-per-build-dir restriction.
#
# Usage:
#   include(${CMAKE_CURRENT_LIST_DIR}/flashstub_helpers.cmake) # or ../../cmake/flashstub_helpers.cmake
#
#   add_flashstub(<target_name>
#       TARGET   CORTEX_M0 | CORTEX_M0PLUS | CORTEX_M3 | CORTEX_M4 | CORTEX_M33 | RV32EC | RV32IMAC
#       SOURCES  <src1.c> [<start.S> ...]
#       [COMPILER CLANG | GCC]
#       [OPT      -Os | -O2 | -O3 | -Oz]
#       [INCLUDES <dir1> ...]
#       [DEFINES  <DEF1> ...]
#       [DEPENDS  <header1> ...]
#       [FLAGS    <extra_flag> ...]
#       [LDSCRIPT <script.ld>]
#       [COMPILE_ONLY]
#       [OBJCOPY_ARGS <arg1> ...]
#       [OUT_BIN  <var_name>]
#   )
#
#   add_flashstub_rs(<target_name>
#       CRATE   <crate_name>
#       OUT     <path/to/flashstub.rs>
#       REGEN   <repo-relative regen dir>
#       BINS    <bin1> [<bin2> ...]
#       [DEPENDS <stub_target1> ...]
#   )
#

include_guard(GLOBAL)

set(_FLASHSTUB_CMAKE_DIR "${CMAKE_CURRENT_LIST_DIR}")

# ----------------------------------------------------------------------------
# Toolchain defaults (overridable via -D or environment)
# ----------------------------------------------------------------------------
set(FLASHSTUB_ARM_CLANG "/arm/llvm_21.1/bin/clang-21" CACHE FILEPATH "ARM Clang compiler for flashstubs")
set(FLASHSTUB_ARM_LLVM_OBJCOPY "/arm/llvm_21.1/bin/llvm-objcopy" CACHE FILEPATH "ARM llvm-objcopy for flashstubs")
set(FLASHSTUB_ARM_LLVM_OBJDUMP "/arm/llvm_21.1/bin/llvm-objdump" CACHE FILEPATH "ARM llvm-objdump for flashstubs")

set(FLASHSTUB_ARM_GCC "/arm/15.2.1/bin/arm-none-eabi-gcc" CACHE FILEPATH "ARM GCC compiler for flashstubs")
set(FLASHSTUB_ARM_GCC_OBJCOPY "/arm/15.2.1/bin/arm-none-eabi-objcopy" CACHE FILEPATH "ARM GCC objcopy for flashstubs")
set(FLASHSTUB_ARM_GCC_OBJDUMP "/arm/15.2.1/bin/arm-none-eabi-objdump" CACHE FILEPATH "ARM GCC objdump for flashstubs")

set(FLASHSTUB_RISCV_CLANG "/riscv/llvm_21.1.8/bin/clang-21" CACHE FILEPATH "RISC-V Clang compiler for flashstubs")
set(FLASHSTUB_RISCV_LLVM_OBJCOPY "/riscv/llvm_21.1.8/bin/llvm-objcopy" CACHE FILEPATH "RISC-V llvm-objcopy for flashstubs")
set(FLASHSTUB_RISCV_LLVM_OBJDUMP "/riscv/llvm_21.1.8/bin/llvm-objdump" CACHE FILEPATH "RISC-V llvm-objdump for flashstubs")
set(FLASHSTUB_RISCV_CLANG_SYSROOT
    "/riscv/llvm_21.1.8/lib/clang-runtimes/riscv32-unknown-elf/riscv32_soft_nofp"
    CACHE PATH "RISC-V Clang sysroot for flashstubs")

set(FLASHSTUB_RISCV_GCC "/riscv/xpack-14.2.0-2/bin/riscv-none-elf-gcc" CACHE FILEPATH "RISC-V GCC compiler for flashstubs")
set(FLASHSTUB_RISCV_GCC_OBJCOPY "/riscv/xpack-14.2.0-2/bin/riscv-none-elf-objcopy" CACHE FILEPATH "RISC-V GCC objcopy for flashstubs")
set(FLASHSTUB_RISCV_GCC_OBJDUMP "/riscv/xpack-14.2.0-2/bin/riscv-none-elf-objdump" CACHE FILEPATH "RISC-V GCC objdump for flashstubs")

# ----------------------------------------------------------------------------
# Target preset resolution
# ----------------------------------------------------------------------------
function(_flashstub_resolve_target target_preset out_arch out_cpu_flags out_default_compiler)
    string(TOUPPER "${target_preset}" _preset)
    if(_preset STREQUAL "CORTEX_M0")
        set(${out_arch} "ARM" PARENT_SCOPE)
        set(${out_cpu_flags} -mthumb -mcpu=cortex-m0 PARENT_SCOPE)
        set(${out_default_compiler} "GCC" PARENT_SCOPE)
    elseif(_preset STREQUAL "CORTEX_M0PLUS")
        set(${out_arch} "ARM" PARENT_SCOPE)
        set(${out_cpu_flags} -mthumb -mcpu=cortex-m0plus PARENT_SCOPE)
        set(${out_default_compiler} "GCC" PARENT_SCOPE)
    elseif(_preset STREQUAL "CORTEX_M3")
        set(${out_arch} "ARM" PARENT_SCOPE)
        set(${out_cpu_flags} -mthumb -mcpu=cortex-m3 PARENT_SCOPE)
        set(${out_default_compiler} "GCC" PARENT_SCOPE)
    elseif(_preset STREQUAL "CORTEX_M4")
        set(${out_arch} "ARM" PARENT_SCOPE)
        set(${out_cpu_flags} -mthumb -mcpu=cortex-m4 PARENT_SCOPE)
        set(${out_default_compiler} "GCC" PARENT_SCOPE)
    elseif(_preset STREQUAL "CORTEX_M33")
        set(${out_arch} "ARM" PARENT_SCOPE)
        set(${out_cpu_flags} -mthumb -mcpu=cortex-m33 PARENT_SCOPE)
        set(${out_default_compiler} "CLANG" PARENT_SCOPE)
    elseif(_preset STREQUAL "RV32EC")
        set(${out_arch} "RISCV" PARENT_SCOPE)
        set(${out_cpu_flags} -march=rv32ec_zicsr -mabi=ilp32e PARENT_SCOPE)
        set(${out_default_compiler} "GCC" PARENT_SCOPE)
    elseif(_preset STREQUAL "RV32IMAC")
        set(${out_arch} "RISCV" PARENT_SCOPE)
        set(${out_cpu_flags} -march=rv32imac_zicsr -mabi=ilp32 PARENT_SCOPE)
        set(${out_default_compiler} "CLANG" PARENT_SCOPE)
    else()
        message(FATAL_ERROR
            "add_flashstub: unknown TARGET '${target_preset}'. "
            "Supported: CORTEX_M0, CORTEX_M0PLUS, CORTEX_M3, CORTEX_M4, CORTEX_M33, RV32EC, RV32IMAC")
    endif()
endfunction()

# ----------------------------------------------------------------------------
# add_flashstub(<target_name> ...)
# ----------------------------------------------------------------------------
function(add_flashstub target_name)
    cmake_parse_arguments(
        ARG
        "COMPILE_ONLY"
        "TARGET;COMPILER;OPT;LDSCRIPT;OUT_BIN"
        "SOURCES;INCLUDES;DEFINES;DEPENDS;FLAGS;OBJCOPY_ARGS"
        ${ARGN}
    )

    if(NOT ARG_TARGET)
        message(FATAL_ERROR "add_flashstub(${target_name}): TARGET is required")
    endif()
    if(NOT ARG_SOURCES)
        message(FATAL_ERROR "add_flashstub(${target_name}): SOURCES is required")
    endif()

    _flashstub_resolve_target("${ARG_TARGET}" _arch _cpu_flags _default_compiler)

    if(ARG_COMPILER)
        string(TOUPPER "${ARG_COMPILER}" _compiler_kind)
    else()
        set(_compiler_kind "${_default_compiler}")
    endif()

    if(ARG_OPT)
        set(_opt "${ARG_OPT}")
    else()
        set(_opt "-Os")
    endif()

    set(_arch_flags "")
    set(_link_extra_flags "")
    if(_arch STREQUAL "ARM")
        if(_compiler_kind STREQUAL "CLANG")
            set(_cc "${FLASHSTUB_ARM_CLANG}")
            set(_objcopy "${FLASHSTUB_ARM_LLVM_OBJCOPY}")
            set(_objdump "${FLASHSTUB_ARM_LLVM_OBJDUMP}")
            list(APPEND _arch_flags --target=arm-none-eabi)
        elseif(_compiler_kind STREQUAL "GCC")
            set(_cc "${FLASHSTUB_ARM_GCC}")
            set(_objcopy "${FLASHSTUB_ARM_GCC_OBJCOPY}")
            set(_objdump "${FLASHSTUB_ARM_GCC_OBJDUMP}")
        else()
            message(FATAL_ERROR "add_flashstub(${target_name}): unknown COMPILER '${_compiler_kind}' (expected CLANG or GCC)")
        endif()
    elseif(_arch STREQUAL "RISCV")
        if(_compiler_kind STREQUAL "CLANG")
            set(_cc "${FLASHSTUB_RISCV_CLANG}")
            set(_objcopy "${FLASHSTUB_RISCV_LLVM_OBJCOPY}")
            set(_objdump "${FLASHSTUB_RISCV_LLVM_OBJDUMP}")
            list(APPEND _arch_flags --target=riscv32)
            if(EXISTS "${FLASHSTUB_RISCV_CLANG_SYSROOT}")
                list(APPEND _arch_flags "--sysroot=${FLASHSTUB_RISCV_CLANG_SYSROOT}")
            endif()
        elseif(_compiler_kind STREQUAL "GCC")
            set(_cc "${FLASHSTUB_RISCV_GCC}")
            set(_objcopy "${FLASHSTUB_RISCV_GCC_OBJCOPY}")
            set(_objdump "${FLASHSTUB_RISCV_GCC_OBJDUMP}")
        else()
            message(FATAL_ERROR "add_flashstub(${target_name}): unknown COMPILER '${_compiler_kind}' (expected CLANG or GCC)")
        endif()
    endif()

    set(_inc_flags "")
    foreach(_dir IN LISTS ARG_INCLUDES)
        get_filename_component(_abs_dir "${_dir}" ABSOLUTE BASE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
        list(APPEND _inc_flags "-I${_abs_dir}")
    endforeach()

    set(_def_flags "")
    foreach(_def IN LISTS ARG_DEFINES)
        list(APPEND _def_flags "-D${_def}")
    endforeach()

    set(_abs_sources "")
    foreach(_src IN LISTS ARG_SOURCES)
        get_filename_component(_abs_src "${_src}" ABSOLUTE BASE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
        list(APPEND _abs_sources "${_abs_src}")
    endforeach()

    set(_abs_depends ${_abs_sources})
    foreach(_dep IN LISTS ARG_DEPENDS)
        get_filename_component(_abs_dep "${_dep}" ABSOLUTE BASE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
        list(APPEND _abs_depends "${_abs_dep}")
    endforeach()

    set(_common_flags
        ${_arch_flags}
        ${_cpu_flags}
        ${_opt}
        -ffreestanding
        -nostdlib
        -fno-builtin
        -Wall
        -Wextra
        ${_def_flags}
        ${_inc_flags}
        ${ARG_FLAGS}
    )

    set(_out_bin "${CMAKE_CURRENT_BINARY_DIR}/${target_name}.bin")
    set(_out_asm "${CMAKE_CURRENT_BINARY_DIR}/${target_name}.asm")

    if(ARG_COMPILE_ONLY)
        set(_out_obj "${CMAKE_CURRENT_BINARY_DIR}/${target_name}.o")
        set(_build_cmd
            COMMAND "${_cc}" ${_common_flags} -c ${_abs_sources} -o "${_out_obj}"
            COMMAND "${_objcopy}" -O binary ${ARG_OBJCOPY_ARGS} "${_out_obj}" "${_out_bin}"
            COMMAND "${_objdump}" -Sd "${_out_obj}" > "${_out_asm}"
        )
    else()
        set(_out_elf "${CMAKE_CURRENT_BINARY_DIR}/${target_name}.elf")
        set(_ld_flags -nostartfiles)
        if(ARG_LDSCRIPT)
            get_filename_component(_abs_ld "${ARG_LDSCRIPT}" ABSOLUTE BASE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
            list(APPEND _abs_depends "${_abs_ld}")
            list(APPEND _ld_flags -T "${_abs_ld}")
        endif()
        set(_build_cmd
            COMMAND "${_cc}" ${_common_flags} ${_ld_flags} ${_abs_sources} -o "${_out_elf}"
            COMMAND "${_objcopy}" -O binary ${ARG_OBJCOPY_ARGS} "${_out_elf}" "${_out_bin}"
            COMMAND "${_objdump}" -Sd "${_out_elf}" > "${_out_asm}"
        )
    endif()

    add_custom_command(
        OUTPUT "${_out_bin}"
        ${_build_cmd}
        COMMAND ${CMAKE_COMMAND} -E echo "Stub ${target_name} [${ARG_TARGET}/${_compiler_kind}] size:"
        COMMAND du -b "${_out_bin}"
        DEPENDS ${_abs_depends}
        COMMENT "Building flashstub ${target_name} [${ARG_TARGET}, ${_compiler_kind}]"
    )

    add_custom_target("${target_name}" ALL DEPENDS "${_out_bin}")

    if(ARG_OUT_BIN)
        set(${ARG_OUT_BIN} "${_out_bin}" PARENT_SCOPE)
    endif()
endfunction()

# ----------------------------------------------------------------------------
# add_flashstub_rs(<target_name> ...)
# ----------------------------------------------------------------------------
function(add_flashstub_rs target_name)
    cmake_parse_arguments(
        ARG
        ""
        "CRATE;OUT;REGEN"
        "BINS;DEPENDS"
        ${ARGN}
    )

    if(NOT ARG_CRATE OR NOT ARG_OUT OR NOT ARG_REGEN OR NOT ARG_BINS)
        message(FATAL_ERROR "add_flashstub_rs(${target_name}): CRATE, OUT, REGEN, and BINS are required")
    endif()

    get_filename_component(_abs_out "${ARG_OUT}" ABSOLUTE BASE_DIR "${CMAKE_CURRENT_SOURCE_DIR}")
    string(REPLACE ";" "," _bins_arg "${ARG_BINS}")

    add_custom_target(
        "${target_name}" ALL
        COMMAND ${CMAKE_COMMAND}
                "-DOUT=${_abs_out}"
                "-DCRATE=${ARG_CRATE}"
                "-DREGEN=${ARG_REGEN}"
                "-DBINS=${_bins_arg}"
                -P "${_FLASHSTUB_CMAKE_DIR}/gen_flashstub_rs.cmake"
        DEPENDS ${ARG_BINS}
        COMMENT "Generating ${_abs_out}"
        VERBATIM
    )

    if(ARG_DEPENDS)
        add_dependencies("${target_name}" ${ARG_DEPENDS})
    endif()
endfunction()
