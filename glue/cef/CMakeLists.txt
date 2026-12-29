# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# O motor das páginas dos WebViews (Degrau 4, ADR 0022): a cola com o CEF, o executável dos processos
# auxiliares e o programa de teste, que não depende do ART. scripts/compilar-cef configura, com o pacote
# do CEF aberto e a libhost compilada pelo cargo.
cmake_minimum_required(VERSION 3.28)
project(motor_da_pagina LANGUAGES C CXX OBJCXX)

set(CEF_PACOTE "" CACHE PATH "O pacote binário do CEF, aberto")
set(HOST_BIBLIOTECA "" CACHE FILEPATH "A libhost.dylib compilada pelo cargo")
set(JNI_CABECALHOS "" CACHE PATH "A pasta do jni.h do libnativehelper do AOSP")
foreach(caminho "${CEF_PACOTE}/include/cef_app.h" "${HOST_BIBLIOTECA}" "${JNI_CABECALHOS}/jni.h")
  if(NOT EXISTS "${caminho}")
    message(FATAL_ERROR "ausente: ${caminho}; use scripts/compilar-cef")
  endif()
endforeach()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_OSX_DEPLOYMENT_TARGET 13.0)
set(CMAKE_CXX_VISIBILITY_PRESET hidden)
set(CMAKE_VISIBILITY_INLINES_HIDDEN ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(CMAKE_BUILD_WITH_INSTALL_RPATH ON)
set(CMAKE_INSTALL_RPATH "@loader_path")
# Nenhum binário guarda caminho desta máquina.
add_compile_options("-ffile-prefix-map=${CEF_PACOTE}=cef"
                    "-ffile-prefix-map=${CMAKE_CURRENT_SOURCE_DIR}=glue/cef")
enable_testing()

# A API em C++ do CEF, que chama a biblioteca dele, carregada em tempo de execução. Fica na versão da
# API de quando o pacote foi escolhido.
file(GLOB_RECURSE FONTES_DO_CEF CONFIGURE_DEPENDS "${CEF_PACOTE}/libcef_dll/*.cc"
     "${CEF_PACOTE}/libcef_dll/*.mm")
add_library(cef_em_cpp STATIC ${FONTES_DO_CEF})
target_include_directories(cef_em_cpp SYSTEM PUBLIC "${CEF_PACOTE}")
target_compile_definitions(cef_em_cpp PUBLIC CEF_API_VERSION=15800 PRIVATE WRAPPING_CEF_SHARED)
target_compile_options(cef_em_cpp PRIVATE -w)

add_library(host SHARED IMPORTED)
set_target_properties(host PROPERTIES
  IMPORTED_LOCATION "${HOST_BIBLIOTECA}"
  IMPORTED_SONAME "@rpath/libhost.dylib"
  INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}/../../crates/host/include")

add_library(motor STATIC cookies.cc motor.cc origens.cc pagina.cc processos.cc requisicoes.cc teclas.cc)
target_link_libraries(motor PUBLIC cef_em_cpp host)

# A biblioteca que o provider de android.webkit carrega, com o repasse da libc de fachada (ADR 0012),
# como todas as do processo do app.
add_library(libc_de_fachada OBJECT ../libc/repasse.c)
target_link_libraries(libc_de_fachada PRIVATE host)
add_library(webview_cef SHARED jni.cc $<TARGET_OBJECTS:libc_de_fachada>)
target_include_directories(webview_cef SYSTEM PRIVATE "${JNI_CABECALHOS}")
target_link_libraries(webview_cef PRIVATE motor)
set_target_properties(webview_cef PROPERTIES
  INSTALL_NAME_DIR "@rpath" BUILD_WITH_INSTALL_NAME_DIR ON)

add_executable(auxiliar-do-cef auxiliar.cc origens.cc renderizador.cc)
target_link_libraries(auxiliar-do-cef PRIVATE cef_em_cpp)

add_executable(teste-da-pagina teste_da_pagina.cc)
target_link_libraries(teste-da-pagina PRIVATE motor)

add_executable(origens-teste origens_teste.cc origens.cc)
add_test(NAME origens-teste COMMAND origens-teste)

add_executable(processos-teste processos_teste.cc processos.cc)
add_test(NAME processos-teste COMMAND processos-teste --type=renderer)

foreach(alvo motor webview_cef auxiliar-do-cef teste-da-pagina origens-teste processos-teste)
  target_compile_options(${alvo} PRIVATE -Wall -Wextra -Wpedantic -Werror)
endforeach()
