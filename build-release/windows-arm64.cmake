# Keep CMake's assembly selection aligned with the compiler target, including
# when CMake itself runs through Windows x64 emulation.
set(CMAKE_SYSTEM_NAME Windows)
set(CMAKE_SYSTEM_PROCESSOR ARM64)

# cmake-rs delegates compiler selection to this file when a toolchain is set.
if("$ENV{HOST}" STREQUAL "$ENV{TARGET}")
  set(compiler_scope HOST)
else()
  set(compiler_scope TARGET)
endif()
foreach(language IN ITEMS C CXX ASM)
  if(language STREQUAL "CXX")
    set(compiler_variable CXX)
  else()
    set(compiler_variable CC)
  endif()
  if(NOT DEFINED CMAKE_${language}_COMPILER)
    foreach(variable IN ITEMS
        "${compiler_variable}_aarch64-pc-windows-msvc"
        "${compiler_variable}_aarch64_pc_windows_msvc"
        "${compiler_scope}_${compiler_variable}"
        "${compiler_variable}")
      if(DEFINED ENV{${variable}} AND NOT "$ENV{${variable}}" STREQUAL "")
        string(REPLACE "\\" "/" compiler_path "$ENV{${variable}}")
        set(CMAKE_${language}_COMPILER "${compiler_path}")
        break()
      endif()
    endforeach()
  endif()
endforeach()

set(CMAKE_C_COMPILER_TARGET aarch64-pc-windows-msvc)
set(CMAKE_CXX_COMPILER_TARGET aarch64-pc-windows-msvc)
set(CMAKE_ASM_COMPILER_TARGET aarch64-pc-windows-msvc)
