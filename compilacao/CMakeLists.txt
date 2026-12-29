# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Build do ART do Android 16 e das dependências dele para macOS arm64, fora do sistema de build
# do AOSP (ADR 0007). Lê os fontes da árvore preparada por scripts/compilar-art em AOSP_FONTES
# (cópia de fontes/aosp/ com os patches de patches/ aplicados) e grava tudo em saida/.
cmake_minimum_required(VERSION 3.28)
project(art_macos LANGUAGES C CXX ASM)

if(NOT CMAKE_SYSTEM_NAME STREQUAL "Darwin" OR NOT CMAKE_SYSTEM_PROCESSOR STREQUAL "arm64")
  message(FATAL_ERROR "este build é só para macOS arm64")
endif()
if(NOT IS_DIRECTORY "${AOSP_FONTES}/art")
  message(FATAL_ERROR "AOSP_FONTES não aponta para a árvore preparada por scripts/compilar-art")
endif()
find_program(PYTHON python3 PATHS /usr/bin NO_DEFAULT_PATH REQUIRED)

# Padrões de linguagem do Soong no Android 16 QPR2 (CStdVersion e CppStdVersion, em
# build/soong/cc/config/global.go).
set(CMAKE_C_STANDARD 23)
set(CMAKE_C_EXTENSIONS ON)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_EXTENSIONS ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(CMAKE_OSX_DEPLOYMENT_TARGET 14.4)

# Binários relocáveis (pacote do Runtime, scripts/empacotar): as bibliotecas e os executáveis acham
# as dependências relativas a quem os carrega, juntas na mesma pasta (o build e o /system/lib64 do
# pacote) ou na lib64 ao lado da bin (o dalvikvm em /system/bin do pacote), e nenhum caminho desta
# máquina fica dentro deles: os fontes aparecem relativos à árvore do AOSP ou ao projeto, e os
# objetos citados na tabela de depuração, relativos ao projeto.
set(CMAKE_BUILD_WITH_INSTALL_RPATH ON)
set(CMAKE_INSTALL_RPATH "@loader_path" "@loader_path/../lib64")
get_filename_component(RAIZ_DO_PROJETO "${CMAKE_CURRENT_SOURCE_DIR}/.." ABSOLUTE)
# Entre os mapas que casam, vale o último: o da árvore do AOSP, que fica dentro do projeto, vem depois.
add_compile_options("-ffile-prefix-map=${RAIZ_DO_PROJETO}=." "-ffile-prefix-map=${AOSP_FONTES}=.")
add_link_options("LINKER:-oso_prefix,${RAIZ_DO_PROJETO}/")

# Cadeia de configurações de release do Android 16 QPR2 (build/release/release_configs): bp4a
# herda de bp3a, que herda de bp2a, bp1a, ap4a e ap3a. A última vence.
set(AOSP_RELEASE ap3a ap4a bp1a bp2a bp3a bp4a)

include(cmake/aosp.cmake)

# Camada de hospedeiro (crates/host): a libhost, com a tabela de tradução das constantes do
# sistema entre os valores do Android e os do macOS (ADR 0008), que as nativas do libcore chamam.
# O cargo a compila em scripts/compilar-art; o build a copia para junto das demais bibliotecas.
if(NOT EXISTS "${HOST_BIBLIOTECA}")
  message(FATAL_ERROR "HOST_BIBLIOTECA não aponta para a libhost.dylib compilada pelo cargo")
endif()
set(LIBHOST "${CMAKE_BINARY_DIR}/libhost.dylib")
add_custom_command(OUTPUT "${LIBHOST}"
  COMMAND "${CMAKE_COMMAND}" -E copy "${HOST_BIBLIOTECA}" "${LIBHOST}"
  DEPENDS "${HOST_BIBLIOTECA}"
  COMMENT "libhost: cópia da biblioteca do cargo"
  VERBATIM)
add_custom_target(libhost_copia DEPENDS "${LIBHOST}")
add_library(host SHARED IMPORTED)
set_target_properties(host PROPERTIES
  IMPORTED_LOCATION "${LIBHOST}"
  IMPORTED_SONAME "@rpath/libhost.dylib"
  INTERFACE_INCLUDE_DIRECTORIES "${CMAKE_CURRENT_SOURCE_DIR}/../crates/host/include")

# A libc de fachada (ADR 0012): o repasse de glue/libc, ligado em cada biblioteca dinâmica e
# executável do build (aosp_biblioteca e os alvos próprios abaixo), define com visibilidade oculta
# as funções da libc que recebem ou devolvem caminho, as de identidade e as que falam com a rede, e
# as repassa à libhost, que traduz o caminho do Android. scripts/teste_libc_de_fachada.py confere
# que só a libhost importa essas funções da libc do sistema.
add_library(libc_de_fachada OBJECT "${CMAKE_CURRENT_SOURCE_DIR}/../glue/libc/repasse.c")
target_compile_options(libc_de_fachada PRIVATE -Wall -Wextra -Werror -fvisibility=hidden)
target_include_directories(libc_de_fachada PRIVATE
  "${CMAKE_CURRENT_SOURCE_DIR}/../crates/host/include")
add_dependencies(libc_de_fachada libhost_copia)

# Diretórios de inclusão que o build do AOSP põe em todo módulo, depois dos do próprio módulo e dos
# das dependências dele (commonGlobalIncludes em build/soong/cc/config/global.go, na tag
# android-16.0.0_r4, lido no gitiles; só os que existem entre os projetos baixados). aosp_biblioteca
# os põe nas opções do módulo, que o CMake escreve depois de todos os diretórios de inclusão: um
# cabeçalho do módulo (os gui/ e ui/ do libhostgraphics) vence o de mesmo nome no global.
set(AOSP_INCLUSOES_GLOBAIS
  system/core/include
  system/logging/liblog/include
  hardware/libhardware/include
  frameworks/native/include
  frameworks/native/opengl/include
)
# Cabeçalhos da libc do Linux que o macOS não tem, depois de todos os outros: só entram onde o
# sistema não traz o arquivo.
include_directories(AFTER "${CMAKE_CURRENT_SOURCE_DIR}/substitutos/include")

# Opções que o Soong põe em todo módulo, antes das do próprio módulo (commonGlobalCflags e
# commonGlobalCppflags em build/soong/cc/config/global.go, na tag android-16.0.0_r4, arquivo lido
# no gitiles; o projeto não é baixado), com os padrões das variáveis de ambiente que o Soong
# consulta: variáveis locais zeradas (-ftrivial-auto-var-init=zero) e informação de depuração
# (-g). Ficam de fora só as de apresentação de mensagens e de caminhos (-fcolor-diagnostics,
# -fmessage-length=0, -no-canonical-prefixes) e as que servem ao lld e ao ELF (-faddrsig,
# -gz=zstd).
set(OPCOES_GLOBAIS_DO_SOONG
  -O2
  -g
  -ftrivial-auto-var-init=zero
  -Wall
  -Wextra
  -Wpointer-arith
  -Wunguarded-availability
  -Werror=bool-operation
  -Werror=date-time
  -Werror=int-conversion
  -Werror=multichar
  -Werror=pragma-pack
  -Werror=pragma-pack-suspicious-include
  -Werror=sizeof-array-div
  -Werror=sizeof-pointer-memaccess
  -Werror=string-plus-int
  -Werror=unreachable-code-loop-increment
  -Wno-error=deprecated-declarations
  -Wno-error=unused-variable
  -Wno-c23-extensions
  -Wno-c99-designator
  -Wno-gnu-folding-constant
  -Wno-inconsistent-missing-override
  -Wno-error=reorder-init-list
  -Wno-reorder-init-list
  -Wno-sign-compare
  -Wno-unused
  -DANDROID
  -DNDEBUG
  -UDEBUG
  -D__compiler_offsetof=__builtin_offsetof
  -D__ANDROID_UNAVAILABLE_SYMBOLS_ARE_WEAK__
  -fdebug-default-version=5
  -ffp-contract=off
  -fno-exceptions
  -fno-strict-aliasing
  -gsimple-template-names
  $<$<COMPILE_LANGUAGE:CXX>:-Wimplicit-fallthrough>
  $<$<COMPILE_LANGUAGE:CXX>:-D_LIBCPP_ENABLE_THREAD_SAFETY_ANNOTATIONS>
  $<$<COMPILE_LANGUAGE:CXX>:-Wno-gnu-include-next>
)

# Opções de montagem (.S) que o Soong põe em todo módulo (commonGlobalAsflags em global.go).
set(OPCOES_DE_MONTAGEM_DO_SOONG
  -D__ASSEMBLY__
  -fdebug-default-version=4
)

# Opções que o Soong põe em todo módulo depois das do próprio módulo, que não as desfazem
# (noOverrideGlobalCflags em global.go). A última é do clang da Apple: o clang 21 das Command Line
# Tools liga -Wunnecessary-virtual-specifier em -Wextra, e os cabeçalhos do ICU, que compilam com
# -Wextra -Werror no AOSP, acusam o aviso.
set(AVISOS_DESLIGADOS_PELO_SOONG
  -Werror=address-of-temporary
  -Werror=dangling
  -Werror=format-insufficient-args
  -Werror=fortify-source
  -Werror=incompatible-function-pointer-types
  -Werror=int-in-bool-context
  -Werror=int-to-pointer-cast
  -Werror=null-dereference
  -Werror=return-type
  -Werror=xor-used-as-pow
  -Wno-missing-field-initializers
  -Wno-packed-non-pod
  -Wno-error=tautological-constant-compare
  -Wno-implicit-int-float-conversion
  -Wno-tautological-overlap-compare
  -Wno-deprecated-copy
  -Wno-zero-as-null-pointer-constant
  -Wno-deprecated-anon-enum-enum-conversion
  -Wno-deprecated-enum-enum-conversion
  -Wno-error=pessimizing-move
  -Wno-non-c-typedef-for-linkage
  -Wno-align-mismatch
  -Wno-error=unused-but-set-parameter
  -Wno-error=deprecated
  -Wno-error=invalid-offsetof
  -Wno-nontrivial-memcall
  -Wno-invalid-specialization
  -Wno-vla-cxx-extension
  -Wno-cast-function-type-mismatch
  -Wno-unnecessary-virtual-specifier
)

# Avisos que o Soong desliga no código de terceiros (external/): os de extraExternalCflags vêm
# antes das opções do módulo, os de noOverrideExternalGlobalCflags depois (global.go).
set(AVISOS_DE_TERCEIROS
  -Wno-enum-compare
  -Wno-enum-compare-switch
  -Wno-null-pointer-arithmetic
  -Wno-psabi
  -Wno-null-pointer-subtraction
  -Wno-string-concatenation
  -Wno-deprecated-non-prototype
  -Wno-unused
  -Wno-unused-but-set-variable
  -Wno-deprecated
  -Wno-tautological-constant-compare
  -Wno-error=range-loop-construct
)
set(AVISOS_DE_TERCEIROS_POR_ULTIMO
  -fcommon
  -Wno-format-insufficient-args
  -Wno-misleading-indentation
  -Wno-unused
  -Wno-unused-parameter
  -Wno-unused-but-set-parameter
  -Wno-unused-variable
  -Wno-unqualified-std-cast-call
  -Wno-array-parameter
  -Wno-gnu-offsetof-extensions
  -Wno-pessimizing-move
  -Wno-pointer-to-int-cast
)

# Opções da cadeia de ferramentas darwin do Soong (darwinCflags em
# build/soong/cc/config/darwin_host.go, lido no gitiles), postas em todo módulo antes das globais.
# -fPIC vem de CMAKE_POSITION_INDEPENDENT_CODE e a versão mínima do macOS, de
# CMAKE_OSX_DEPLOYMENT_TARGET (o Soong usa 10.14; aqui é 14.4, por os_sync_wait_on_address). A
# última silencia o aviso de opção sem uso que o clang dá na montagem (.S), que recebe as opções
# da família do módulo (OPCOES_DO_ART).
set(OPCOES_DO_HOSPEDEIRO
  -funwind-tables
  -fno-omit-frame-pointer
  -fstack-protector-strong
  -DMACOSX_DEPLOYMENT_TARGET=${CMAKE_OSX_DEPLOYMENT_TARGET}
  -Wno-unused-command-line-argument
)

# Opções globais do ART, de art/build/art.go para o hospedeiro, na configuração do Degrau 0:
# coleta por marcação e varredura, sem read barrier, página de tamanho variável.
set(OPCOES_DO_ART
  -O3
  -g
  -DNDEBUG
  -fno-exceptions
  -D__STDC_FORMAT_MACROS
  -D__STDC_CONSTANT_MACROS
  -DART_DEFAULT_GC_TYPE_IS_MS
  -DART_STACK_OVERFLOW_GAP_arm=8192
  -DART_STACK_OVERFLOW_GAP_arm64=8192
  -DART_STACK_OVERFLOW_GAP_riscv64=8192
  -DART_STACK_OVERFLOW_GAP_x86=8192
  -DART_STACK_OVERFLOW_GAP_x86_64=8192
  -DART_PAGE_SIZE_AGNOSTIC=1
  -DUSE_D8_DESUGAR=1
  -Wframe-larger-than=1744
  -DART_FRAME_SIZE_LIMIT=1744
  -DART_BASE_ADDRESS=0x70000000
  -DART_BASE_ADDRESS_MIN_DELTA=-0x1000000
  -DART_BASE_ADDRESS_MAX_DELTA=0x1000000
)

# Cabeçalhos.
aosp_cabecalhos(MODULO fmtlib_headers)
aosp_cabecalhos(MODULO jni_headers)
aosp_cabecalhos(MODULO libbase_headers)
aosp_cabecalhos(MODULO libprocessgroup_headers)
aosp_cabecalhos(MODULO libcutils_headers)
aosp_cabecalhos(MODULO liblog_headers)
aosp_cabecalhos(MODULO libgtest_prod_headers)

# Dependências de fora do ART.
aosp_biblioteca(MODULO fmtlib TIPO STATIC)
# Como no hospedeiro do AOSP, as bibliotecas que os módulos pedem em shared_libs saem dinâmicas:
# uma cópia só de cada uma no processo (o estado global do libbase e do liblog, por exemplo).
aosp_biblioteca(MODULO liblog TIPO SHARED)
aosp_biblioteca(MODULO libbase TIPO SHARED)
aosp_biblioteca(MODULO libz TIPO SHARED)
aosp_biblioteca(MODULO libziparchive TIPO SHARED)
aosp_biblioteca(MODULO libtinyxml2 TIPO STATIC)
aosp_biblioteca(MODULO liblz4 TIPO SHARED)
aosp_biblioteca(MODULO liblzma TIPO SHARED)
aosp_biblioteca(MODULO libcpu_features-utils TIPO STATIC)
aosp_biblioteca(MODULO libcpu_features-hwcaps TIPO STATIC)
# O Android.bp do cpu_features só lista a implementação de Linux; no macOS a detecção é por
# sysctl, no arquivo que o próprio projeto traz para isso (com a definição que o CMake dele faz).
aosp_biblioteca(MODULO libcpu_features TIPO STATIC OPCOES -DHAVE_SYSCTLBYNAME=1
  SEM_FONTES external/cpu_features/src/impl_aarch64_linux_or_android.c
  FONTES "${AOSP_FONTES}/external/cpu_features/src/impl_aarch64_macos_or_iphone.c")

# Flags do aconfig.
aosp_flags_aconfig(MODULO art-aconfig-flags-lib PACOTE com.android.art.flags
  DECLARACOES art/build/flags/art-flags.aconfig)
aosp_flags_aconfig(MODULO art-aconfig-rw-flags-lib PACOTE com.android.art.rw.flags
  DECLARACOES art/build/flags/art-rw-flags.aconfig)
aosp_flags_aconfig(MODULO libcore-aconfig-flags-native-lib PACOTE com.android.libcore
  DECLARACOES libcore/libcore.aconfig)

# O macOS não tem <elf.h>. O libelffile usa o do musl (MIT), copiado para um diretório só com ele,
# para não trazer os demais cabeçalhos do musl para a frente dos do sistema.
configure_file("${AOSP_FONTES}/external/musl/include/elf.h" "${AOSP_GERADO}/elf/elf.h" COPYONLY)

# ART. Os Android.bp do ART desligam o darwin em art_defaults; o porte os compila de novo.
set(DARWIN_NO_PORTE "o Degrau 0 porta o ART para macOS (ADR 0003)")
aosp_cabecalhos(MODULO dlmalloc)
aosp_cabecalhos(MODULO art_libartbase_headers)
aosp_cabecalhos(MODULO libart_headers)
aosp_cabecalhos(MODULO art_cmdlineparser_headers)
aosp_cabecalhos(MODULO cpp-define-generator-definitions)
aosp_cabecalhos(MODULO jni_platform_headers)
aosp_cabecalhos(MODULO libnativehelper_header_only)
aosp_cabecalhos(MODULO libart-compiler_jit_headers)
aosp_cabecalhos(MODULO libdexfile_external_headers)
aosp_cabecalhos(MODULO libdexfile_all_headers)
aosp_cabecalhos(MODULO libnativebridge-headers)
aosp_cabecalhos(MODULO libnativeloader-headers)
# O AOSP desliga o libunwindstack no darwin, e no macOS o ART não desenrola a pilha nativa
# (native_stack_dump.cc). Entram os cabeçalhos e um substituto com as duas funções virtuais que o
# libart pede na ligação.
aosp_cabecalhos(MODULO libunwindstack SO_PROPRIOS)
add_library(unwindstack_macos STATIC substitutos/unwindstack_macos.cc)
target_compile_options(unwindstack_macos PRIVATE ${OPCOES_DO_ART} -Wall -Wextra -Werror)
# Os cabeçalhos do libunwindstack incluem <elf.h>, que o macOS não tem; sem o do musl antes, o
# sistema de arquivos sem distinção de caixa entrega o unwindstack/Elf.h.
target_include_directories(unwindstack_macos BEFORE PRIVATE "${AOSP_GERADO}/elf")
target_link_libraries(unwindstack_macos PRIVATE aosp_libunwindstack aosp_libbase_headers)

aosp_biblioteca(MODULO libartpalette TIPO SHARED OPCOES ${OPCOES_DO_ART})
aosp_operator_out(MODULO art_libartbase_operator_srcs)
aosp_biblioteca(MODULO libartbase TIPO SHARED OPCOES ${OPCOES_DO_ART})
aosp_operator_out(MODULO dexfile_operator_srcs)
aosp_biblioteca(MODULO libdexfile TIPO SHARED OPCOES ${OPCOES_DO_ART})
aosp_biblioteca(MODULO libprofile TIPO SHARED OPCOES ${OPCOES_DO_ART})
aosp_biblioteca(MODULO libelffile TIPO STATIC OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}")
target_include_directories(aosp_libelffile PUBLIC "${AOSP_GERADO}/elf")
aosp_biblioteca(MODULO libnativebridge TIPO SHARED OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}")
aosp_biblioteca(MODULO libnativeloader TIPO SHARED OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}")
# O Android.bp põe no darwin o sigchain_fake.cc, que aborta quando o runtime registra os
# tratadores de sinal ao iniciar; o sigchain.cc tem os ramos de macOS e entra no lugar.
aosp_biblioteca(MODULO libsigchain TIPO SHARED OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}"
  SEM_FONTES art/sigchainlib/sigchain_fake.cc
  FONTES "${AOSP_FONTES}/art/sigchainlib/sigchain.cc")
# android_handle_signal vem do libdl do Android, declarada fraca; como no libart com o HWASan, o
# ligador da Apple precisa de -U para aceitá-la sem definição.
target_link_options(aosp_libsigchain PRIVATE -Wl,-U,_android_handle_signal)
aosp_biblioteca(MODULO libodrstatslog TIPO STATIC OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}")

# asm_defines.h: o asm_defines.cc é compilado para montagem (-S) e make_header.py tira dela as
# constantes de layout que a montagem do ART usa, como o cc_object e o cc_genrule do AOSP.
aosp_biblioteca(MODULO asm_defines.s TIPO OBJECT OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}")
target_link_libraries(aosp_asm_defines.s PRIVATE aosp_art_aconfig_flags_lib)
add_custom_command(
  OUTPUT "${AOSP_GERADO}/asm_defines/asm_defines.h"
  COMMAND "${PYTHON}" -I "${FERRAMENTAS}/para_arquivo.py"
    "${AOSP_GERADO}/asm_defines/asm_defines.h" "${PYTHON}" -I
    "${AOSP_FONTES}/art/tools/cpp-define-generator/make_header.py"
    "$<TARGET_OBJECTS:aosp_asm_defines.s>"
  DEPENDS "$<TARGET_OBJECTS:aosp_asm_defines.s>"
    "${AOSP_FONTES}/art/tools/cpp-define-generator/make_header.py"
  COMMENT "asm_defines.h"
  VERBATIM)
add_custom_target(asm_defines_h DEPENDS "${AOSP_GERADO}/asm_defines/asm_defines.h")
aosp_registrar_gerado(MODULO cpp-define-generator-asm-support
  CABECALHOS "${AOSP_GERADO}/asm_defines" ALVO asm_defines_h)
aosp_cabecalhos(MODULO libart_generated_headers)

aosp_operator_out(MODULO art_operator_srcs)
# O nterp, o interpretador em montagem: o gerador do AOSP junta os tratadores, e o resultado sai no
# formato do Mach-O (ferramentas/nterp_macho.py).
set(MTERP "${AOSP_FONTES}/art/runtime/interpreter/mterp")
file(GLOB FONTES_DO_NTERP CONFIGURE_DEPENDS "${MTERP}/arm64ng/*.S")
add_custom_command(
  OUTPUT "${AOSP_GERADO}/mterp/mterp_arm64ng.S"
  COMMAND "${PYTHON}" -I "${FERRAMENTAS}/nterp_macho.py" "${MTERP}/gen_mterp.py"
    "${AOSP_GERADO}/mterp/mterp_arm64ng.S" ${FONTES_DO_NTERP}
  DEPENDS "${FERRAMENTAS}/nterp_macho.py" "${FERRAMENTAS}/montagem_macho.py"
    "${MTERP}/gen_mterp.py" "${MTERP}/common/gen_setup.py"
    "${AOSP_FONTES}/art/libdexfile/dex/dex_instruction_list.h" ${FONTES_DO_NTERP}
  COMMENT "nterp em montagem do Mach-O"
  VERBATIM)
aosp_registrar_gerado(MODULO libart_mterp.arm64ng
  ARQUIVOS "${AOSP_GERADO}/mterp/mterp_arm64ng.S")
# Como no AOSP, o libart junta o runtime (libart-runtime) e o compilador JIT (libart-compiler), que
# monta as instruções com a vixl.
list(APPEND AOSP_DEPENDENCIAS_FORA libunwindstack)
aosp_biblioteca(MODULO libart-runtime TIPO SHARED ARQUIVO art OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}" MONTAGEM_MACHO)
target_link_libraries(aosp_libart_runtime PRIVATE aosp_libunwindstack unwindstack_macos)
aosp_cabecalhos(MODULO art_disassembler_headers)
aosp_biblioteca(MODULO libvixl TIPO STATIC)
aosp_operator_out(MODULO art_compiler_operator_srcs)
# No Android.bp, os dois últimos fontes são da variante arm, que o arm64 também usa e que o AOSP
# compila junto.
aosp_biblioteca(MODULO libart-compiler TIPO STATIC OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}"
  FONTES "${AOSP_FONTES}/art/compiler/optimizing/instruction_simplifier_shared.cc"
    "${AOSP_FONTES}/art/compiler/optimizing/nodes_shared.cc")
# O escalonador guarda um campo que só a variante arm lê, e o art_defaults liga o aviso.
target_compile_options(aosp_libart_compiler PRIVATE -Wno-unused-private-field)
# O jit_create do compilador e o que o runtime chama dele estão num arquivo só: a biblioteca entra
# inteira, e o resto dela é o que esse arquivo usa.
target_link_libraries(aosp_libart_runtime PRIVATE
  "$<LINK_LIBRARY:WHOLE_ARCHIVE,aosp_libart_compiler>" aosp_libvixl)
# Quem pede libart nos Android.bp liga o libart-runtime.
add_library(aosp_libart ALIAS aosp_libart_runtime)
# Funções do HWASan que o ART declara fracas e só chama se existirem. No ELF, referência fraca
# sem definição vale nulo; o ligador da Apple exige -U para aceitá-la sem definição.
target_link_options(aosp_libart_runtime PRIVATE
  -Wl,-U,___hwasan_handle_longjmp -Wl,-U,___hwasan_tag_pointer)

aosp_biblioteca(MODULO libnativehelper_any_vm TIPO STATIC)
aosp_biblioteca(MODULO libnativehelper TIPO SHARED)
aosp_biblioteca(MODULO libnativehelper_compat_libc++ TIPO STATIC)
# No hospedeiro, o dalvikvm traz o libsigchain inteiro (whole_static_libs, com uma nota no
# Android.bp, b/183102427, dizendo que devia ser shared_libs). No Linux os símbolos do executável
# se sobrepõem aos do libsigchain.so que o libart liga; no macOS, com o espaço de nomes em dois
# níveis, o libart ficaria com a sua cópia e o dalvikvm com outra, cada uma com a sua cadeia de
# sinais. Aqui o dalvikvm liga o libsigchain.dylib, o mesmo do libart.
aosp_biblioteca(MODULO dalvikvm TIPO EXECUTABLE OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}" INTEIRAS_DINAMICAS libsigchain)
aosp_biblioteca(MODULO libopenjdkjvm TIPO SHARED OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}")
# O processo do app com o hospedeiro de janela (Degrau 1, ADR 0014): inicia o hospedeiro da libhost
# na thread principal, que o AppKit exige, cria a VM numa thread com pilha de 8 MiB, como o dalvikvm
# (as mesmas opções e a mesma classe com main), e entrega a principal ao laço do hospedeiro. Fica
# numa biblioteca, que o executável processo-do-app e a abertura pelo Lançador de cada app (ADR 0027)
# carregam. Liga o libsigchain dinâmico, como o dalvikvm acima, e a libc de fachada.
add_library(libprocesso-do-app SHARED
  "${CMAKE_CURRENT_SOURCE_DIR}/../glue/processo/processo_do_app.cpp")
set_target_properties(libprocesso-do-app PROPERTIES OUTPUT_NAME processo-do-app)
target_compile_options(libprocesso-do-app PRIVATE ${OPCOES_GLOBAIS_DO_SOONG} -Werror)
target_link_libraries(libprocesso-do-app PRIVATE aosp_libnativehelper aosp_libsigchain
  libc_de_fachada host)
# O executável só liga a libhost, que carrega a biblioteca acima. O do Lançador só liga o sistema: a
# pasta do Runtime ele só conhece ao abrir.
add_executable(processo-do-app "${CMAKE_CURRENT_SOURCE_DIR}/../glue/processo/principal.c")
target_compile_options(processo-do-app PRIVATE -Wall -Wextra -Werror)
target_link_libraries(processo-do-app PRIVATE host)
add_dependencies(processo-do-app libprocesso-do-app)
add_executable(lancador "${CMAKE_CURRENT_SOURCE_DIR}/../glue/processo/lancador.c")
target_compile_options(lancador PRIVATE -Wall -Wextra -Werror)
target_link_libraries(lancador PRIVATE "-framework CoreFoundation")
target_include_directories(lancador PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/../crates/host/include")
# O do APK Runtime.app, que só abre a janela do Runtime em vigor (ADR 0049).
add_executable(janela "${CMAKE_CURRENT_SOURCE_DIR}/../glue/processo/janela.c")
target_compile_options(janela PRIVATE -Wall -Wextra -Werror)
target_link_libraries(janela PRIVATE "-framework CoreFoundation" "-framework Security")
target_include_directories(janela PRIVATE "${CMAKE_CURRENT_SOURCE_DIR}/../crates/host/include")
# As preferências de idioma e de hora do Mac, lidas fora do sandbox do app (ADR 0041).
add_executable(preferencias-do-mac "${CMAKE_CURRENT_SOURCE_DIR}/../glue/processo/preferencias.c")
target_compile_options(preferencias-do-mac PRIVATE -Wall -Wextra -Werror)
target_link_libraries(preferencias-do-mac PRIVATE "-framework CoreFoundation")

# BoringSSL. No darwin, o AOSP a compila sem montagem (OPENSSL_NO_ASM, em sources.bp).
aosp_biblioteca(MODULO bcm_object TIPO OBJECT)
aosp_registrar_gerado(MODULO bcm_object ARQUIVOS "$<TARGET_OBJECTS:aosp_bcm_object>")
aosp_biblioteca(MODULO libcrypto TIPO SHARED)
aosp_biblioteca(MODULO libcrypto TIPO STATIC VARIANTE_ESTATICA)
aosp_biblioteca(MODULO libcrypto_static TIPO STATIC)
aosp_biblioteca(MODULO libssl TIPO SHARED)
aosp_biblioteca(MODULO libssl TIPO STATIC VARIANTE_ESTATICA)

# Conscrypt: a parte nativa (libjavacrypto, que o AOSP desliga no darwin) e os fontes gerados do
# jar, como nas genrules do Android.bp: o NativeConstants.java, escrito pelo
# conscrypt_generate_constants a partir dos cabeçalhos da BoringSSL, e o StaticBlocklist.java,
# gerado por awk. O ConscryptStatsLog.java do AOSP sai do stats-log-api-gen sobre o
# frameworks/proto_logging e escreve no statsd pelo framework-statsd, que o Runtime não tem; no
# lugar dele entra o do próprio Conscrypt para builds fora da plataforma
# (common/src/main/java/org/conscrypt/metrics), com as mesmas constantes e assinaturas e escrita por
# reflexão, reempacotado em com.android.org.conscrypt como o srcgen do Conscrypt faz com os demais.
# O jar é compilado com o boot classpath (scripts/compilar-boot-classpath), que lê os três de
# gerado/conscrypt.
aosp_biblioteca(MODULO conscrypt_generate_constants TIPO EXECUTABLE)
set(CONSCRYPT_JAVA "${AOSP_GERADO}/conscrypt/com/android/org/conscrypt")
add_custom_command(
  OUTPUT "${CONSCRYPT_JAVA}/NativeConstants.java"
  COMMAND "${PYTHON}" -I "${FERRAMENTAS}/para_arquivo.py" "${CONSCRYPT_JAVA}/NativeConstants.java"
    "$<TARGET_FILE:aosp_conscrypt_generate_constants>" com.android.org.conscrypt
  DEPENDS aosp_conscrypt_generate_constants "${FERRAMENTAS}/para_arquivo.py"
  COMMENT "conscrypt: NativeConstants.java"
  VERBATIM)
set(LISTA_DE_BLOQUEIO "${AOSP_FONTES}/external/conscrypt/constants/src/gen/java")
add_custom_command(
  OUTPUT "${CONSCRYPT_JAVA}/StaticBlocklist.java"
  COMMAND "${PYTHON}" -I "${FERRAMENTAS}/para_arquivo.py" "${CONSCRYPT_JAVA}/StaticBlocklist.java"
    /usr/bin/awk -v package=com.android.org.conscrypt
    -f "${LISTA_DE_BLOQUEIO}/generate_blocklist.awk"
    "${LISTA_DE_BLOQUEIO}/cert_verify_proc_blocklist.inc"
  DEPENDS "${LISTA_DE_BLOQUEIO}/generate_blocklist.awk"
    "${LISTA_DE_BLOQUEIO}/cert_verify_proc_blocklist.inc" "${FERRAMENTAS}/para_arquivo.py"
  COMMENT "conscrypt: StaticBlocklist.java"
  VERBATIM)
set(STATS_LOG_DO_CONSCRYPT "${AOSP_FONTES}/external/conscrypt/common/src/main/java")
string(APPEND STATS_LOG_DO_CONSCRYPT "/org/conscrypt/metrics/ConscryptStatsLog.java")
add_custom_command(
  OUTPUT "${CONSCRYPT_JAVA}/metrics/ConscryptStatsLog.java"
  COMMAND "${PYTHON}" -I "${FERRAMENTAS}/para_arquivo.py"
    "${CONSCRYPT_JAVA}/metrics/ConscryptStatsLog.java" /usr/bin/sed
    -e "s/^package org\\.conscrypt\\.metrics;/package com.android.org.conscrypt.metrics;/"
    -e "s/^import org\\.conscrypt\\./import com.android.org.conscrypt./"
    "${STATS_LOG_DO_CONSCRYPT}"
  DEPENDS "${STATS_LOG_DO_CONSCRYPT}" "${FERRAMENTAS}/para_arquivo.py"
  COMMENT "conscrypt: ConscryptStatsLog.java"
  VERBATIM)
add_custom_target(conscrypt_java ALL
  DEPENDS "${CONSCRYPT_JAVA}/NativeConstants.java" "${CONSCRYPT_JAVA}/StaticBlocklist.java"
    "${CONSCRYPT_JAVA}/metrics/ConscryptStatsLog.java")
aosp_biblioteca(MODULO libjavacrypto TIPO SHARED
  HABILITAR_DARWIN "o Runtime usa o Conscrypt como provedor de criptografia e TLS")

# ICU4C. O libicu_jni, que o ART carrega antes do libjavacore, liga o libicuuc e o libicui18n
# dinâmicos. No hospedeiro, o Android.bp põe no libicu uma cópia inteira dos dois; no Linux, a
# interposição de símbolos do ELF faz o processo usar uma cópia só, mas no macOS cada biblioteca
# usa a própria, e a segunda cópia do udata.cpp inicializava o ICU de novo ("libicuuc has already
# been initialized"). O libicu liga os dois dinâmicos, como no Android.
aosp_cabecalhos(MODULO icu4c_extra_headers)
aosp_cabecalhos(MODULO libicuuc_headers)
aosp_cabecalhos(MODULO libicui18n_headers)
aosp_biblioteca(MODULO libicuuc_stubdata TIPO STATIC)
aosp_biblioteca(MODULO libandroidicuinit TIPO STATIC)
aosp_biblioteca(MODULO libicuuc TIPO SHARED)
aosp_biblioteca(MODULO libicui18n TIPO SHARED)
aosp_biblioteca(MODULO libicu_static TIPO STATIC)
aosp_biblioteca(MODULO libicu TIPO SHARED INTEIRAS_DINAMICAS libicuuc libicui18n)
aosp_biblioteca(MODULO libcutils_sockets TIPO STATIC)
aosp_biblioteca(MODULO libcutils TIPO STATIC)
# Cópia por clone do APFS (sem ocupar disco), refeita a cada configuração: as raízes do Runtime não
# têm link para fora delas, que a fachada de sistema de arquivos recusa (ADR 0012).
function(copiar_por_clone origem destino)
  file(REMOVE "${destino}")
  execute_process(COMMAND cp -c "${origem}" "${destino}" RESULT_VARIABLE resultado)
  if(NOT resultado EQUAL 0)
    message(FATAL_ERROR "cópia de ${origem} para ${destino} falhou")
  endif()
  set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${origem}")
endfunction()
# Dados do ICU: o libandroidicuinit os procura em $ANDROID_I18N_ROOT/etc/icu/icudt<versão>l.dat,
# como no hospedeiro do AOSP (icu-data_host_i18n_apex). A raiz do i18n do build é um diretório com
# uma cópia do arquivo que o external/icu traz (Unicode-3.0).
file(GLOB DADOS_DO_ICU "${AOSP_FONTES}/external/icu/icu4c/source/stubdata/icudt*l.dat")
list(LENGTH DADOS_DO_ICU quantidade_de_dados_do_icu)
if(NOT quantidade_de_dados_do_icu EQUAL 1)
  message(FATAL_ERROR "esperado um icudt*l.dat em external/icu/icu4c/source/stubdata")
endif()
get_filename_component(NOME_DOS_DADOS_DO_ICU "${DADOS_DO_ICU}" NAME)
file(MAKE_DIRECTORY "${CMAKE_BINARY_DIR}/raiz/i18n/etc/icu")
copiar_por_clone("${DADOS_DO_ICU}" "${CMAKE_BINARY_DIR}/raiz/i18n/etc/icu/${NOME_DOS_DADOS_DO_ICU}")
# Dados de fuso horário: o libcore e o libandroidicuinit os procuram em $ANDROID_TZDATA_ROOT, no
# layout do módulo com.android.tzdata que o hospedeiro do AOSP instala (os prebuilt_root_host de
# system/timezone/output_data): etc/tz/tzdata e etc/tz/tz_version, e em etc/tz/versioned/9 os
# mesmos dois, que o TimeZone do Java lê de lá, os arquivos .res do ICU e as listas de fusos. A raiz do tzdata do build tem cópias deles (dados de
# domínio público, os do IANA, e Unicode-3.0, os do ICU).
set(DADOS_DE_FUSO "${AOSP_FONTES}/system/timezone/output_data")
set(RAIZ_DO_TZDATA "${CMAKE_BINARY_DIR}/raiz/tzdata/etc/tz")
file(MAKE_DIRECTORY "${RAIZ_DO_TZDATA}/versioned/9/icu")
foreach(par IN ITEMS "iana/tzdata|tzdata" "version/tz_version|tz_version"
    "iana/tzdata|versioned/9/tzdata" "version/tz_version|versioned/9/tz_version"
    "android/tzlookup.xml|versioned/9/tzlookup.xml"
    "android/telephonylookup.xml|versioned/9/telephonylookup.xml"
    "icu_overlay/metaZones.res|versioned/9/icu/metaZones.res"
    "icu_overlay/timezoneTypes.res|versioned/9/icu/timezoneTypes.res"
    "icu_overlay/windowsZones.res|versioned/9/icu/windowsZones.res"
    "icu_overlay/zoneinfo64.res|versioned/9/icu/zoneinfo64.res")
  string(REPLACE "|" ";" par "${par}")
  list(GET par 0 origem)
  list(GET par 1 destino)
  if(NOT EXISTS "${DADOS_DE_FUSO}/${origem}")
    message(FATAL_ERROR "system/timezone/output_data/${origem} ausente")
  endif()
  copiar_por_clone("${DADOS_DE_FUSO}/${origem}" "${RAIZ_DO_TZDATA}/${destino}")
endforeach()
aosp_biblioteca(MODULO libicu_jni TIPO SHARED)
# cutils/trace.h inclui <stdatomic.h>, e a libc++ da Apple recusa <atomic> depois dele antes do
# C++23; no C++23, o <stdatomic.h> da libc++ é o próprio <atomic>.
set_target_properties(aosp_libicu_jni PROPERTIES CXX_STANDARD 23)


# Nativas do libcore, que o AOSP desliga no darwin (core_native_default_flags).
set(LIBCORE_NO_PORTE "as nativas do libcore entram no Runtime com o ART (ADR 0003)")
aosp_biblioteca(MODULO libexpat TIPO SHARED)
aosp_biblioteca(MODULO libfdlibm TIPO STATIC)
aosp_biblioteca(MODULO libziparchive TIPO STATIC VARIANTE_ESTATICA)
aosp_biblioteca(MODULO libandroidio TIPO SHARED
  HABILITAR_DARWIN "${LIBCORE_NO_PORTE}")
aosp_biblioteca(MODULO libjavacore TIPO SHARED
  OPCOES -include "${CMAKE_CURRENT_SOURCE_DIR}/substitutos/libcore_macos.h"
  HABILITAR_DARWIN "${LIBCORE_NO_PORTE}")
# O ojluni traz os ramos de macOS do OpenJDK, escolhidos pelas mesmas definições que o build do
# OpenJDK usa no macOS, no lugar das que o Android.bp põe para glibc e musl (-DLINUX). EPoll,
# LinuxNativeDispatcher e LinuxWatchService são JNI de interfaces só do Linux (epoll, mntent,
# inotify), ligadas por nome; sem eles, os métodos nativos dessas classes não resolvem.
aosp_biblioteca(MODULO libopenjdk TIPO SHARED
  OPCOES -D_ALLBSD_SOURCE -DMACOSX -D_DARWIN_UNLIMITED_SELECT
  HABILITAR_DARWIN "${LIBCORE_NO_PORTE}"
  SEM_FONTES libcore/ojluni/src/main/native/EPoll.c
    libcore/ojluni/src/main/native/LinuxNativeDispatcher.c
    libcore/ojluni/src/main/native/LinuxWatchService.c)
# O ramo de macOS do io_util_md.c normaliza nomes de arquivo com o CoreFoundation, como no OpenJDK.
target_link_libraries(aosp_libopenjdk PRIVATE "-framework CoreFoundation")
foreach(alvo IN ITEMS aosp_libjavacore aosp_libopenjdk)
  target_link_libraries(${alvo} PRIVATE host)
  add_dependencies(${alvo} libhost_copia)
endforeach()

# Teste do libartbase no hospedeiro.
add_executable(libartbase_no_macos testes/libartbase_no_macos.cc)
target_compile_options(libartbase_no_macos PRIVATE ${OPCOES_DO_ART} -Wall -Wextra -Werror)
target_link_libraries(libartbase_no_macos PRIVATE aosp_libartbase libc_de_fachada host)

# Gtests do libartbase da meta D0.7, os arquivos de teste da lista fechada em
# tests/degrau-0-art-macos/subconjunto-d0.7.txt, num executável como o art_libartbase_tests do AOSP:
# o main dos gtests do ART (art/test/common/gtest_main.cc, sobre o executor isolado do
# gtest_extras), o CommonArtTest e os auxiliares de teste do libartbase, e o CommonRuntimeTest do
# runtime, que o flags_test usa. No AOSP o executável liga o libartd inteiro estático e não compila
# no darwin (libart-gtest-defaults). Aqui ele leva os objetos do libart-runtime do build, sem a
# variante de depuração: o CommonRuntimeTest usa funções que o libart compila com visibilidade
# oculta e não exporta; as demais bibliotecas entram dinâmicas.
# O clang da Apple acusa a conversão de char8_t para char32_t nos impressores do googletest
# (-Wcharacter-conversion), que o clang do AOSP não acusa; o aviso sai do googletest e de quem
# inclui os cabeçalhos dele.
set(OPCOES_DO_GOOGLETEST -Wno-character-conversion)
aosp_biblioteca(MODULO libgtest TIPO STATIC)
aosp_biblioteca(MODULO libgmock TIPO STATIC)
aosp_biblioteca(MODULO libgtest_isolated TIPO STATIC
  OPCOES -include "${CMAKE_CURRENT_SOURCE_DIR}/substitutos/temp_failure_retry.h")
foreach(alvo IN ITEMS aosp_libgtest aosp_libgmock aosp_libgtest_isolated)
  target_compile_options(${alvo} PRIVATE ${OPCOES_DO_GOOGLETEST})
endforeach()
file(STRINGS "${CMAKE_CURRENT_SOURCE_DIR}/../tests/degrau-0-art-macos/subconjunto-d0.7.txt"
  LINHAS_DE_GTEST REGEX "^gtest\t")
set(FONTES_DOS_GTESTS)
foreach(linha IN LISTS LINHAS_DE_GTEST)
  string(REGEX REPLACE "^gtest\t" "" arquivo "${linha}")
  list(APPEND FONTES_DOS_GTESTS "${AOSP_FONTES}/art/${arquivo}")
endforeach()
add_executable(art_libartbase_tests
  ${FONTES_DOS_GTESTS}
  "${AOSP_FONTES}/art/test/common/gtest_main.cc"
  "${AOSP_FONTES}/art/libartbase/base/common_art_test.cc"
  "${AOSP_FONTES}/art/libartbase/base/testing.cc"
  "${AOSP_FONTES}/art/runtime/common_runtime_test.cc"
  $<TARGET_OBJECTS:aosp_libart_runtime> $<TARGET_OBJECTS:aosp_libart_runtime_montagem>)
# Opções de art_defaults e de art_test_defaults (art/build/Android.bp, art/test/Android.bp) depois
# das do ART; sem RTTI, como todo módulo do Soong que não pede rtti.
target_compile_options(art_libartbase_tests PRIVATE ${OPCOES_GLOBAIS_DO_SOONG} ${OPCOES_DO_HOSPEDEIRO}
  ${OPCOES_DO_ART} -fno-rtti -Wno-invalid-offsetof -Wno-used-but-marked-unused -Wno-deprecated -Wno-missing-noreturn
  -Wno-sign-compare -Wno-deprecated-dynamic-exception-spec -Wno-frame-larger-than=
  ${OPCOES_DO_GOOGLETEST} ${AVISOS_DESLIGADOS_PELO_SOONG})
target_include_directories(art_libartbase_tests PRIVATE
  "${AOSP_FONTES}/art/libartbase" "${AOSP_FONTES}/art/runtime" "${AOSP_FONTES}/art/libdexfile"
  "${AOSP_FONTES}/libnativehelper/header_only_include")
get_target_property(LIGACOES_DO_LIBART aosp_libart_runtime LINK_LIBRARIES)
get_target_property(OPCOES_DE_LIGACAO_DO_LIBART aosp_libart_runtime LINK_OPTIONS)
target_link_libraries(art_libartbase_tests PRIVATE libc_de_fachada host aosp_libgtest_isolated aosp_libgmock
  ${LIGACOES_DO_LIBART} aosp_libartbase aosp_libdexfile aosp_libprofile aosp_libziparchive
  aosp_libbase aosp_liblog)
target_link_options(art_libartbase_tests PRIVATE ${OPCOES_DE_LIGACAO_DO_LIBART})
add_dependencies(art_libartbase_tests aosp_libart_runtime_apelidos)

# A biblioteca nativa dos run-tests do ART (scripts/run_tests_do_art.py), fora do pacote. Acha o libart e as
# demais pelo executável, para valer com a VM de qualquer pacote. Ficam fora fontes de testes que não
# estão no conjunto: a 137-cfi desenrola a pilha nativa, o que o ART não faz no macOS, e a
# 004-SignalTest e a 2037-thread-name-inherit usam o contexto do sinal e o pthread_setname_np do Linux.
aosp_biblioteca(MODULO libarttest TIPO SHARED OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}"
  SEM_FONTES art/test/004-SignalTest/signaltest.cc art/test/137-cfi/cfi.cc
    art/test/2037-thread-name-inherit/thread_name_inherit.cc)
aosp_biblioteca(MODULO libarttest_external TIPO SHARED OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}")
# O desmontador, com que o compilador escreve o código gerado no texto que os testes conferem.
aosp_biblioteca(MODULO libart-disassembler TIPO SHARED OPCOES ${OPCOES_DO_ART}
  HABILITAR_DARWIN "${DARWIN_NO_PORTE}")
set_target_properties(aosp_libarttest aosp_libarttest_external aosp_libart_disassembler PROPERTIES
  LIBRARY_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bibliotecas-de-teste"
  INSTALL_RPATH "@loader_path;@executable_path/../lib64")
# O 656-annotation-lookup-generic-jni a carrega por um carregador que procura o arquivo pelo nome do
# Android.
add_custom_command(TARGET aosp_libarttest_external POST_BUILD
  COMMAND "${CMAKE_COMMAND}" -E create_symlink libarttest_external.dylib
    "${CMAKE_BINARY_DIR}/bibliotecas-de-teste/libarttest_external.so"
  VERBATIM)

# Bibliotecas de imagem e de fonte da pilha gráfica (Degrau B, parte gráfica da B.2), na tag do
# libhwui (ADR 0011), cada uma sob a licença aceita só para ela no G1: o libpng, o libjpeg-turbo e o
# FreeType, estáticos como no libandroid_runtime de hospedeiro do AOSP.
aosp_biblioteca(MODULO libpng TIPO STATIC)
aosp_biblioteca(MODULO libjpeg TIPO STATIC)
aosp_biblioteca(MODULO libft2 TIPO STATIC)

# Framework (Degrau B, B.2): o libandroidfw e as fontes de core/jni do caminho até
# Application.onCreate, num libandroid_runtime ligado ao libnativehelper e ao ICU dinâmicos do ART,
# mais os nativos do Runtime em glue/jni (ADR 0010) e a pilha gráfica, abaixo.
aosp_cabecalhos(MODULO native_headers)
aosp_cabecalhos(MODULO libsystem_headers)
aosp_cabecalhos(MODULO libutils_binder_headers)
aosp_cabecalhos(MODULO libutils_headers)
aosp_biblioteca(MODULO libutils_binder TIPO STATIC)
aosp_biblioteca(MODULO libutils TIPO SHARED)
aosp_biblioteca(MODULO libincfs-utils TIPO STATIC)
aosp_biblioteca(MODULO libandroidfw_pathutils TIPO STATIC)
# O CursorWindow.cpp, que leva ao Java os resultados do SQLite, está só nos alvos android e
# host_linux do Android.bp, por causa do libbinder, que patches/frameworks/base/0075 tira dele.
aosp_biblioteca(MODULO libandroidfw TIPO STATIC
  FONTES "${AOSP_FONTES}/frameworks/base/libs/androidfw/CursorWindow.cpp")
# O SQLite do Android (Degrau 5, D5.6), com as funções e as ordenações que o Android registra em cada
# banco (libsqlite3_android), sobre o ICU dinâmico do libcore. Os bancos ficam em arquivos do app, e a
# libc de fachada traduz os caminhos deles como em qualquer biblioteca do build. No macOS o SQLite
# guarda a zona de alocação padrão e pergunta a ela o tamanho de cada bloco; a que o processo do app
# põe na frente para o motor das páginas (crates/host/src/zona_de_alocacao.rs) não é dona de nenhum e
# responde zero. Com a opção, ele usa malloc e free, como no Android.
aosp_biblioteca(MODULO libsqlite3_android TIPO STATIC)
aosp_biblioteca(MODULO libsqlite TIPO STATIC OPCOES -DSQLITE_WITHOUT_ZONEMALLOC)
file(STRINGS fontes-do-core-jni.txt LINHAS_DO_CORE_JNI REGEX "^[^#]" ENCODING UTF-8)
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS fontes-do-core-jni.txt)
# Nove fontes da lista estão fora do alvo darwin do Android.bp e compilam no macOS: as seis do SQLite,
# que o hospedeiro Linux do AOSP também compila; a memória que o
# system_server compartilha com o app (ApplicationSharedMemory, pedida por bindApplication desde que a
# flag applicationSharedMemoryEnabled ligou) e os contadores de invalidação de cache que moram nela
# (PropertyInvalidatedCache), e o espaço de nomes de bibliotecas nativas do carregador de classes do
# app (ClassLoaderFactory, B.5). No Android a região é ashmem; no hospedeiro, o ashmem do libcutils
# é um arquivo temporário já apagado. O espaço de nomes é do libnativeloader do ART, que no
# hospedeiro não cria espaço de nomes: as bibliotecas do app são do carregador do Degrau 2.
set(CORE_JNI_DO_ALVO_ANDROID android_app_PropertyInvalidatedCache.cpp
  android_database_CursorWindow.cpp android_database_SQLiteCommon.cpp
  android_database_SQLiteConnection.cpp android_database_SQLiteDebug.cpp
  android_database_SQLiteGlobal.cpp android_database_SQLiteRawStatement.cpp
  com_android_internal_os_ApplicationSharedMemory.cpp com_android_internal_os_ClassLoaderFactory.cpp)
set(FONTES_DO_CORE_JNI)
set(FONTES_DO_CORE_JNI_DO_ALVO_ANDROID)
foreach(fonte IN LISTS LINHAS_DO_CORE_JNI)
  if(fonte IN_LIST CORE_JNI_DO_ALVO_ANDROID)
    list(APPEND FONTES_DO_CORE_JNI_DO_ALVO_ANDROID "${AOSP_FONTES}/frameworks/base/core/jni/${fonte}")
  else()
    list(APPEND FONTES_DO_CORE_JNI "frameworks/base/core/jni/${fonte}")
  endif()
endforeach()

# A pilha gráfica (Degrau B, parte gráfica da B.2): o libhwui de hospedeiro e as dependências dele,
# na tag android-16.0.0_r1 do libhwui (ADR 0011), em bibliotecas estáticas que o libandroid_runtime
# liga, como o de hospedeiro do AOSP.
aosp_cabecalhos(MODULO vulkan_headers)
aosp_cabecalhos(MODULO libnativebase_headers)
aosp_cabecalhos(MODULO libnativedisplay_headers)
aosp_cabecalhos(MODULO libnativewindow_headers)
aosp_cabecalhos(MODULO libarect_headers)
aosp_cabecalhos(MODULO libmath_headers)
aosp_cabecalhos(MODULO libminikin_headers)
aosp_cabecalhos(MODULO libhostgraphics_headers)
aosp_cabecalhos(MODULO android_graphics_apex_headers)
aosp_cabecalhos(MODULO android_graphics_jni_headers)
aosp_cabecalhos(MODULO libandroid_headers_private)
aosp_biblioteca(MODULO libarect TIPO STATIC)
aosp_biblioteca(MODULO libmath TIPO STATIC)
aosp_biblioteca(MODULO libui-types TIPO STATIC)
aosp_biblioteca(MODULO libhostgraphics TIPO STATIC)
aosp_biblioteca(MODULO webp-headers TIPO STATIC)
aosp_biblioteca(MODULO libwebp-decode TIPO STATIC)
aosp_biblioteca(MODULO libwebp-encode TIPO STATIC)
aosp_biblioteca(MODULO libwuffs_mirror_release_c TIPO STATIC)
aosp_biblioteca(MODULO libharfbuzz_ng TIPO STATIC)
aosp_biblioteca(MODULO libharfbuzz_subset TIPO STATIC)

# O hifenizador em Rust do minikin (frameworks/minikin/rust): o cargo compila o crate da árvore
# preparada (compilacao/rust/minikin, a biblioteca estática que o Soong chama libminikin_rust_ffi) e,
# pelo build.rs, gera a ponte em C++ das regras do cxxbridge no AOSP: o rust/cxx.h
# (cxx-bridge-header), o cabeçalho e o fonte da ponte. O libminikin_from_rust_to_cpp compila o lado
# em C++ dela, como no AOSP; o diretório dele entra só com aspas, como o do libminikin (abaixo).
set(PONTE_DO_MINIKIN "${AOSP_GERADO}/minikin_ponte")
set(RUST_DO_MINIKIN "${CMAKE_CURRENT_SOURCE_DIR}/rust/minikin")
set(CARGO_DO_MINIKIN "$ENV{CARGO_HOME}/minikin")
add_custom_command(
  OUTPUT "${PONTE_DO_MINIKIN}/minikin_cxx_bridge.rs.h"
    "${PONTE_DO_MINIKIN}/minikin_cxx_bridge_generated.cpp" "${PONTE_DO_MINIKIN}/rust/cxx.h"
    "${CARGO_DO_MINIKIN}/release/libminikin.a"
  COMMAND "${CMAKE_COMMAND}" -E env "PONTE_DO_MINIKIN=${PONTE_DO_MINIKIN}"
    cargo build --release --locked --quiet --manifest-path "${RUST_DO_MINIKIN}/Cargo.toml"
    --target-dir "${CARGO_DO_MINIKIN}"
  DEPENDS "${RUST_DO_MINIKIN}/Cargo.toml" "${RUST_DO_MINIKIN}/Cargo.lock"
    "${RUST_DO_MINIKIN}/build.rs" "${AOSP_FONTES}/frameworks/minikin/rust/minikin.rs"
    "${AOSP_FONTES}/frameworks/minikin/rust/hyphenator.rs"
  COMMENT "minikin: crate em Rust e ponte do cxx"
  VERBATIM)
add_custom_target(minikin_rust DEPENDS "${PONTE_DO_MINIKIN}/minikin_cxx_bridge.rs.h"
  "${CARGO_DO_MINIKIN}/release/libminikin.a")
aosp_registrar_gerado(MODULO cxx-bridge-header CABECALHOS "${PONTE_DO_MINIKIN}" ALVO minikin_rust)
aosp_registrar_gerado(MODULO libminikin_cxx_bridge_header CABECALHOS "${PONTE_DO_MINIKIN}"
  ALVO minikin_rust)
aosp_registrar_gerado(MODULO libminikin_cxx_bridge_code
  ARQUIVOS "${PONTE_DO_MINIKIN}/minikin_cxx_bridge_generated.cpp" ALVO minikin_rust)
aosp_biblioteca(MODULO libminikin_from_rust_to_cpp TIPO STATIC DIRETORIO_COM_ASPAS)
# O Locale.h do minikin toma o lugar do <locale.h> da libc no APFS sem distinção de caixa. O minikin
# entra com o que o Android.bp põe em build debuggable (ENABLE_ASSERTION e o Debug.cpp): fora do
# Linux, Hyphenator::loadBinaryForRust termina em MINIKIN_NOT_REACHED, que sem ENABLE_ASSERTION não é
# nada, e o -Werror=return-type do Soong, que o módulo não desliga, para a compilação. O build de
# hospedeiro do AOSP (o do layoutlib) é eng ou userdebug; com isso, as asserções do minikin valem.
aosp_biblioteca(MODULO libminikin TIPO STATIC DIRETORIO_COM_ASPAS OPCOES -DENABLE_ASSERTION
  FONTES "${AOSP_FONTES}/frameworks/minikin/libs/minikin/Debug.cpp")
# Do Skia fica de fora o codec de fotos RAW, que pede o dng_sdk e o piex, fora do Runtime de vez
# (G1; patches/external/skia/0001 tira o codec da configuração de macOS). O SkImageGeneratorCG.cpp,
# o decodificador do alvo darwin sobre o CoreGraphics e o ImageIO, também fica de fora: é API do
# sistema fora da camada de hospedeiro (G7), e nada no Skia, no libhwui nem no framework o chama.
aosp_biblioteca(MODULO libskia TIPO STATIC
  SEM_FONTES
    external/skia/src/codec/SkRawCodec.cpp
    external/skia/src/ports/SkImageGeneratorCG.cpp
  SEM_DEPENDENCIAS libdng_sdk libpiex)
# O pixel de 32 bits na ordem do Android, RGBA: o Skia usa BGRA no macOS, e o código nativo do app que
# escreve num Bitmap, ou o Java que copia os pixels dele, veria o vermelho e o azul trocados. Vale
# para quem inclui os cabeçalhos do Skia. O buffer da janela tem o mesmo formato (ADR 0015).
target_compile_definitions(aosp_libskia PUBLIC SK_R32_SHIFT=0)
# O libhwui de hospedeiro. Fica de fora o jni/YuvToJpegEncoder.cpp, que pede o libultrahdr e o
# image_io: o libultrahdr leva a licença de tecnologia da Adobe (adobe_hdr_gain_map_license), fora
# do G1, e fica fora do Runtime por decisão do coordenador de 2026-12-19 (patches/frameworks/base/0002
# tira o YuvImage do registro). O libnativehelper_jvm lê os campos do FileDescriptor e do Buffer do
# OpenJDK; no ART vale o libnativehelper do próprio ART, como no libandroid_runtime, e o libziparchive
# comum no lugar da variante para o incfs.
aosp_biblioteca(MODULO libhwui TIPO STATIC
  SEM_FONTES frameworks/base/libs/hwui/jni/YuvToJpegEncoder.cpp
  SEM_DEPENDENCIAS libdng_sdk libpiex libnativehelper_jvm libziparchive_for_incfs libultrahdr
    libimage_io)
# O RenderThread de hospedeiro bate no ritmo da janela (patches/frameworks/base/0065).
target_link_libraries(aosp_libhwui PRIVATE aosp_libnativehelper aosp_libziparchive host)
# A API com que o libjnigraphics do Android chega aos bitmaps, que o Android.bp só compila no alvo
# Android: a cola a entrega aos shims (glue/jni/ligacoes.cpp).
target_sources(aosp_libhwui PRIVATE
  "${AOSP_FONTES}/frameworks/base/libs/hwui/apex/android_bitmap.cpp")

# O libandroid_runtime liga o libhwui e as dependências dele como o de hospedeiro do AOSP. Ficam sem
# ligar: a entrada (libinput; o MotionEvent e o KeyEvent dele entram abaixo) e as flags lidas do aparelho (server_configurable_flags, libguiflags),
# que as fontes compiladas não usam; o codec de RAW (libdng_sdk, libpiex e os leitores de metadados
# dele, libbinary_parse, libimage_type_recognition e libtiff_directory) e o libultrahdr com o que só
# ele usa (libimage_io, libjpegdecoder, libjpegencoder), fora do Runtime. O libnativehelper_jvm lê os
# campos do FileDescriptor e do Buffer do OpenJDK e aborta sem eles; no ART vale o libnativehelper do
# próprio ART. Os dados de reserva do ICU (libicuuc_stubdata) dariam ao módulo uma cópia própria do
# estado do ICU: ele liga o libicuuc e o libicui18n dinâmicos, os mesmos do libcore.
aosp_biblioteca(MODULO libandroid_runtime TIPO SHARED SO_FONTES ${FONTES_DO_CORE_JNI}
  FONTES ${FONTES_DO_CORE_JNI_DO_ALVO_ANDROID}
  SEM_DEPENDENCIAS libbinary_parse libdng_sdk libguiflags libimage_io libimage_type_recognition
    libinput libjpegdecoder libjpegencoder libnativehelper_jvm libpiex libtiff_directory
    libultrahdr libziparchive_for_incfs server_configurable_flags libicuuc_stubdata)
target_link_libraries(aosp_libandroid_runtime PRIVATE aosp_libnativehelper aosp_libnativeloader
  aosp_libziparchive aosp_libsqlite host)
add_dependencies(aosp_libandroid_runtime libhost_copia)
# O MotionEvent e o KeyEvent nativos (Degrau 1, D1.6; ADR 0014) e a velocidade do dedo, que as listas
# medem a cada toque: do libinput, só o Input.cpp e o VelocityTracker.cpp, sem o Parcel do libbinder (patches/frameworks/native/0001), com o que ele usa gerado do próprio AOSP: os
# cabeçalhos das constantes, dos .aidl (ferramentas/constantes_aidl.py), e os rótulos de tecla e de
# eixo, dos cabeçalhos do NDK (ferramentas/rotulos_de_entrada.py), no lugar do InputEventLabels.cpp,
# que inclui cabeçalhos do kernel do Linux (ADR 0002).
set(ENTRADA_GERADA "${AOSP_GERADO}/entrada")
set(AIDL_DA_ENTRADA "${AOSP_FONTES}/frameworks/native/libs/input/android/os")
set(CABECALHOS_DA_ENTRADA)
foreach(nome IN ITEMS IInputConstants MotionEventFlag PointerCaptureMode PointerIconType)
  set(cabecalho "${ENTRADA_GERADA}/include/android/os/${nome}.h")
  add_custom_command(OUTPUT "${cabecalho}"
    COMMAND "${PYTHON}" -I "${FERRAMENTAS}/constantes_aidl.py" "${AIDL_DA_ENTRADA}/${nome}.aidl"
      "${cabecalho}"
    DEPENDS "${AIDL_DA_ENTRADA}/${nome}.aidl" "${AIDL_DA_ENTRADA}/IInputConstants.aidl"
      "${FERRAMENTAS}/constantes_aidl.py"
    COMMENT "constantes de ${nome}.aidl"
    VERBATIM)
  list(APPEND CABECALHOS_DA_ENTRADA "${cabecalho}")
endforeach()
set(NDK_DA_ENTRADA "${AOSP_FONTES}/frameworks/native/include/android")
add_custom_command(OUTPUT "${ENTRADA_GERADA}/rotulos.cpp"
  COMMAND "${PYTHON}" -I "${FERRAMENTAS}/rotulos_de_entrada.py" "${NDK_DA_ENTRADA}/keycodes.h"
    "${NDK_DA_ENTRADA}/input.h" "${ENTRADA_GERADA}/rotulos.cpp"
  DEPENDS "${NDK_DA_ENTRADA}/keycodes.h" "${NDK_DA_ENTRADA}/input.h"
    "${FERRAMENTAS}/rotulos_de_entrada.py"
  COMMENT "rótulos de tecla e de eixo"
  VERBATIM)
target_sources(aosp_libandroid_runtime PRIVATE ${CABECALHOS_DA_ENTRADA}
  "${ENTRADA_GERADA}/rotulos.cpp" "${AOSP_FONTES}/frameworks/native/libs/input/Input.cpp"
  "${AOSP_FONTES}/frameworks/native/libs/input/VelocityTracker.cpp")
target_include_directories(aosp_libandroid_runtime PRIVATE "${ENTRADA_GERADA}/include")
# A cola de JNI do Runtime (glue/jni): o registro dos nativos, com os do libhwui pelo registro de
# hospedeiro do próprio libhwui (apex/LayoutlibLoader.cpp); os de Binder, Parcel, MessageQueue,
# Process e Trace (ADR 0010); o objeto de contexto do registro de serviços (B.3); e o
# IncrementalManager e o VerityUtils sem incfs nem fs-verity (B.4); o DebugStore e o
# GraphicsEnvironment sem driver de GPU (B.5); as transações de SurfaceControl sobre o compositor do
# host e o vsync do DisplayEventReceiver sobre o relógio de quadros do host (B.6, ADR 0013); o
# canal de entrada da janela e o mapa de caracteres do teclado virtual sobre o host (B.6, ADR 0010);
# a janela nativa, a superfície em que o libhwui desenha, os nativos de Surface e de
# BLASTBufferQueue e as camadas de SurfaceControl sobre o hospedeiro (Degrau 1, ADR 0014 e 0015).
# Compilada com as opções do Soong e os avisos como erro.
set(COLA_JNI "${CMAKE_CURRENT_SOURCE_DIR}/../glue/jni")
target_sources(aosp_libandroid_runtime PRIVATE "${COLA_JNI}/registro.cpp" "${COLA_JNI}/binder.cpp"
  "${COLA_JNI}/parcel.cpp" "${COLA_JNI}/fila_de_mensagens.cpp" "${COLA_JNI}/processo.cpp"
  "${COLA_JNI}/rastreamento.cpp" "${COLA_JNI}/servicos.cpp" "${COLA_JNI}/sistema_de_arquivos.cpp"
  "${COLA_JNI}/depuracao.cpp" "${COLA_JNI}/ambiente_grafico.cpp" "${COLA_JNI}/composicao.cpp"
  "${COLA_JNI}/receptor_de_quadros.cpp" "${COLA_JNI}/canal_de_entrada.cpp"
  "${COLA_JNI}/receptor_de_entrada.cpp"
  "${COLA_JNI}/mapa_de_teclas.cpp" "${COLA_JNI}/hospedeiro.cpp" "${COLA_JNI}/cofre.cpp" "${COLA_JNI}/superficie.cpp")
# As funções do Runtime que os shims de bionic chamam (crates/shims, ADR 0019).
target_sources(aosp_libandroid_runtime PRIVATE "${COLA_JNI}/ligacoes.cpp")
# O fuso horário, os idiomas e o formato de hora do usuário (ADR 0041).
target_sources(aosp_libandroid_runtime PRIVATE "${COLA_JNI}/fuso.cpp" "${COLA_JNI}/idioma.cpp")
# A rede do processo, para o serviço connectivity (ADR 0042).
target_sources(aosp_libandroid_runtime PRIVATE "${COLA_JNI}/rede.cpp")
target_include_directories(aosp_libandroid_runtime PRIVATE
  "${CMAKE_CURRENT_SOURCE_DIR}/../crates/shims/include")
# O libstats_jni do Runtime, que o StatsLog carrega pelo nome: sem statsd, o átomo é descartado.
add_library(stats_jni SHARED "${COLA_JNI}/estatisticas.cpp")
target_compile_options(stats_jni PRIVATE ${OPCOES_GLOBAIS_DO_SOONG} -Werror)
target_link_libraries(stats_jni PRIVATE aosp_libnativehelper libc_de_fachada host)
# O libframework-connectivity-tiramisu-jni do Runtime, que o TrafficStats carrega pelo nome: sem
# contagem de tráfego por uid, nenhum nativo é registrado.
add_library(framework-connectivity-tiramisu-jni SHARED "${COLA_JNI}/conectividade.cpp")
target_compile_options(framework-connectivity-tiramisu-jni PRIVATE ${OPCOES_GLOBAIS_DO_SOONG}
  -Werror)
target_link_libraries(framework-connectivity-tiramisu-jni PRIVATE aosp_libnativehelper libc_de_fachada
  host)
# O libframework-connectivity-jni do Runtime, que o NetworkUtils carrega pelo nome.
add_library(framework-connectivity-jni SHARED "${COLA_JNI}/rede_do_processo.cpp")
target_compile_options(framework-connectivity-jni PRIVATE ${OPCOES_GLOBAIS_DO_SOONG} -Werror)
target_link_libraries(framework-connectivity-jni PRIVATE aosp_libnativehelper libc_de_fachada host)
# Raiz do sistema do Runtime ($ANDROID_ROOT, o /system da fachada) com o build.prop do projeto, o
# platform.xml do frameworks/base (as permissões divididas que o gerente de permissões do Runtime
# responde, B.4), o mapa de fontes do sistema (B.5) e o mapa de caracteres do teclado virtual
# (B.6): os XML de configuração do projeto em etc/, a Roboto do external/roboto-fonts em fonts/ e o
# Virtual.kcm do frameworks/base em usr/keychars/, no layout do Android. O framework-res.apk entra em
# framework/ por scripts/compilar-framework. São cópias, não links: a fachada (B.7) recusa link que
# sai da raiz mapeada.
configure_file("${CMAKE_CURRENT_SOURCE_DIR}/sistema/build.prop"
  "${CMAKE_BINARY_DIR}/raiz/sistema/build.prop" COPYONLY)
configure_file("${AOSP_FONTES}/frameworks/base/data/etc/platform.xml"
  "${CMAKE_BINARY_DIR}/raiz/sistema/etc/permissions/platform.xml" COPYONLY)
foreach(xml IN ITEMS font_fallback.xml fonts.xml)
  configure_file("${CMAKE_CURRENT_SOURCE_DIR}/sistema/etc/${xml}"
    "${CMAKE_BINARY_DIR}/raiz/sistema/etc/${xml}" COPYONLY)
endforeach()
configure_file("${AOSP_FONTES}/external/roboto-fonts/Roboto-Regular.ttf"
  "${CMAKE_BINARY_DIR}/raiz/sistema/fonts/Roboto-Regular.ttf" COPYONLY)
configure_file("${AOSP_FONTES}/frameworks/base/data/keyboards/Virtual.kcm"
  "${CMAKE_BINARY_DIR}/raiz/sistema/usr/keychars/Virtual.kcm" COPYONLY)
