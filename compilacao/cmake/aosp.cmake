# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Funções que transformam módulos dos Android.bp em alvos do CMake.
#
# As propriedades de cada módulo (fontes, opções, diretórios de inclusão, dependências) vêm dos
# Android.bp da árvore preparada em AOSP_FONTES, lidas por ferramentas/blueprint.py para o alvo
# darwin arm64. Aqui só se decide o tipo de cada biblioteca, as fontes geradas e as dependências
# que não entram no macOS, sempre com o motivo.

set(FERRAMENTAS "${CMAKE_CURRENT_LIST_DIR}/../ferramentas")
set(SUBSTITUTOS_BP "${CMAKE_CURRENT_LIST_DIR}/../blueprint/substitutos.bp")
set(AOSP_GERADO "${CMAKE_BINARY_DIR}/gerado")
file(REMOVE "${AOSP_GERADO}/propriedades-nao-lidas.txt")

# Android.bp lidos, relativos a AOSP_FONTES. A lista cresce com as metas do Degrau 0.
set(AOSP_ARQUIVOS_BP
  art/build/Android.bp
  art/build/flags/Android.bp
  art/libartbase/Android.bp
  art/libartpalette/Android.bp
  art/runtime/Android.bp
  external/fmtlib/Android.bp
  external/googletest/googlemock/Android.bp
  external/googletest/googletest/Android.bp
  external/tinyxml2/Android.bp
  external/vixl/Android.bp
  external/zlib/Android.bp
  libnativehelper/Android.bp
  system/libbase/Android.bp
  system/libziparchive/Android.bp
  system/core/libcutils/Android.bp
  system/core/libprocessgroup/Android.bp
  system/logging/liblog/Android.bp
  art/cmdline/Android.bp
  art/compiler/Android.bp
  art/dalvikvm/Android.bp
  art/disassembler/Android.bp
  art/libdexfile/Android.bp
  art/libelffile/Android.bp
  art/libnativebridge/Android.bp
  art/libnativeloader/Android.bp
  art/libprofile/Android.bp
  art/odrefresh/Android.bp
  art/openjdkjvm/Android.bp
  art/sigchainlib/Android.bp
  art/test/Android.bp
  art/tools/cpp-define-generator/Android.bp
  external/cpu_features/Android.bp
  external/dlmalloc/Android.bp
  external/lz4/lib/Android.bp
  external/lzma/Android.bp
  system/unwinding/libunwindstack/Android.bp
  external/boringssl/Android.bp
  external/boringssl/sources.bp
  external/conscrypt/Android.bp
  external/expat/Android.bp
  external/fdlibm/Android.bp
  external/icu/Android.bp
  external/icu/android_icu4c/Android.bp
  external/icu/android_icu4j/libcore_bridge/src/native/Android.bp
  external/icu/icu4c/source/Android.bp
  external/icu/icu4c/source/common/Android.bp
  external/icu/icu4c/source/i18n/Android.bp
  external/icu/libandroidicuinit/Android.bp
  external/icu/libicu/Android.bp
  external/icu/libicu/src/Android.bp
  system/testing/gtest_extras/gtest_isolated/Android.bp
  libcore/NativeCode.bp
  libcore/luni/src/main/native/Android.bp
  libcore/ojluni/src/main/native/Android.bp
  frameworks/native/Android.bp
  system/core/libsystem/Android.bp
  system/core/libutils/Android.bp
  system/core/libutils/binder/Android.bp
  system/incremental_delivery/incfs/Android.bp
  frameworks/base/libs/androidfw/Android.bp
  frameworks/base/core/jni/Android.bp
  external/harfbuzz_ng/Android.bp
  external/skia/Android.bp
  external/sqlite/android/Android.bp
  external/sqlite/dist/Android.bp
  external/vulkan-headers/Android.bp
  external/webp/Android.bp
  external/wuffs-mirror-release-c/Android.bp
  frameworks/av/Android.bp
  frameworks/base/libs/hostgraphics/Android.bp
  frameworks/base/libs/hwui/Android.bp
  frameworks/minikin/Android.bp
  frameworks/minikin/libs/minikin/Android.bp
  frameworks/native/libs/arect/Android.bp
  frameworks/native/libs/math/Android.bp
  frameworks/native/libs/nativebase/Android.bp
  frameworks/native/libs/nativedisplay/Android.bp
  frameworks/native/libs/nativewindow/Android.bp
  frameworks/native/libs/ui/Android.bp
  external/freetype/Android.bp
  external/libjpeg-turbo/Android.bp
  external/libpng/Android.bp
)

# Dependências declaradas nos Android.bp que não entram no build em macOS, com o motivo.
set(AOSP_DEPENDENCIAS_FORA
  # O código gerado por aconfig.py não lê o armazenamento de flags do Android.
  libaconfig_storage_read_api_cc
)

# Opções de GCC que o Soong tira das opções dos módulos antes de chamar o clang
# (ClangUnknownCflags em build/soong/cc/config/clang.go, na tag android-16.0.0_r4, lido no gitiles).
set(AOSP_OPCOES_DESCONHECIDAS_DO_CLANG
  -finline-functions -finline-limit=64 -fno-canonical-system-headers -Wno-clobbered
  -fno-devirtualize -fno-tree-sra -fprefetch-loop-arrays -funswitch-loops -Wmaybe-uninitialized
  -Wno-error=clobbered -Wno-error=maybe-uninitialized -Wno-extended-offsetof
  -Wno-free-nonheap-object -Wno-literal-suffix -Wno-maybe-uninitialized -Wno-old-style-declaration
  -Wno-unused-local-typedefs -fdiagnostics-color -fuse-init-array -fgcse-after-reload
  -frerun-cse-after-loop -frename-registers -fno-strict-volatile-bitfields -fno-align-jumps
  -mthumb-interwork -fno-builtin-sin -fno-caller-saves -fno-early-inlining
  -fno-move-loop-invariants -fno-partial-inlining -fno-tree-copy-prop -fno-tree-loop-optimize
  -finline-limit=300 -fno-inline-functions-called-once -mfpmath=sse -mbionic
  --enable-stdcall-fixup)

# Fontes geradas declaradas nos Android.bp que não entram no build em macOS, com o motivo. A lista
# é preenchida no CMakeLists.txt, junto do motivo de cada uma.
set(AOSP_GERADOS_FORA)

function(_aosp_ler_modulo prefixo modulo variante)
  set(argumentos)
  foreach(arquivo IN LISTS AOSP_ARQUIVOS_BP)
    list(APPEND argumentos --arquivo "${arquivo}")
    set_property(DIRECTORY "${CMAKE_SOURCE_DIR}" APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
      "${AOSP_FONTES}/${arquivo}")
  endforeach()
  file(RELATIVE_PATH substitutos "${AOSP_FONTES}" "${SUBSTITUTOS_BP}")
  set_property(DIRECTORY "${CMAKE_SOURCE_DIR}" APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
    "${SUBSTITUTOS_BP}" "${FERRAMENTAS}/blueprint.py")
  set(saida "${AOSP_GERADO}/modulos/${prefixo}.cmake")
  execute_process(
    COMMAND "${PYTHON}" -I "${FERRAMENTAS}/blueprint.py" cmake --raiz "${AOSP_FONTES}"
      --arquivo "${substitutos}" ${argumentos}
      --modulo "${modulo}" --variante "${variante}" --prefixo "${prefixo}" --saida "${saida}"
    RESULT_VARIABLE resultado
    ERROR_VARIABLE erro)
  if(NOT resultado EQUAL 0)
    message(FATAL_ERROR "blueprint.py falhou para ${modulo}: ${erro}")
  endif()
  include("${saida}")
  foreach(campo DIRETORIO SRCS SRCS_GERADAS NAO_LIDAS CFLAGS CPPFLAGS CONLYFLAGS ASFLAGS
      INCLUDE_DIRS LOCAL_INCLUDE_DIRS EXPORT_INCLUDE_DIRS EXPORT_SYSTEM_INCLUDE_DIRS HEADER_LIBS
      EXPORT_HEADER_LIB_HEADERS STATIC_LIBS WHOLE_STATIC_LIBS SHARED_LIBS GENERATED_SOURCES
      GENERATED_HEADERS ENABLED C_STD CPP_STD RTTI)
    set(${prefixo}_${campo} "${${prefixo}_${campo}}" PARENT_SCOPE)
  endforeach()
  # Registro das propriedades de cada módulo que o build não lê (ver blueprint.py).
  string(JOIN ", " nao_lidas ${${prefixo}_NAO_LIDAS})
  file(APPEND "${AOSP_GERADO}/propriedades-nao-lidas.txt" "${modulo}: ${nao_lidas}\n")
endfunction()

# Nome do alvo do CMake para um módulo do AOSP. O sufixo "#impl" escolhe a implementação de uma
# biblioteca com stubs no Soong; aqui só existe a implementação.
function(_aosp_alvo_da_dependencia saida nome)
  string(REPLACE "#impl" "" nome "${nome}")
  string(REPLACE "-" "_" alvo "aosp_${nome}")
  string(REPLACE "+" "x" alvo "${alvo}")
  set(${saida} "${alvo}" PARENT_SCOPE)
endfunction()

function(_aosp_ligar alvo modulo tipo_de_ligacao)
  set(dependencias ${ARGN})
  list(REMOVE_DUPLICATES dependencias)
  foreach(dependencia IN LISTS dependencias)
    string(REPLACE "#impl" "" sem_sufixo "${dependencia}")
    if(sem_sufixo IN_LIST AOSP_DEPENDENCIAS_FORA)
      continue()
    endif()
    _aosp_alvo_da_dependencia(destino "${dependencia}")
    # static_libs e whole_static_libs pedem a variante estática, quando o módulo tem as duas.
    if(tipo_de_ligacao MATCHES "^(ESTATICA|INTEIRA)$" AND TARGET "${destino}_estatica")
      set(destino "${destino}_estatica")
    endif()
    if(NOT TARGET "${destino}")
      message(FATAL_ERROR "${modulo} depende de ${dependencia}, sem alvo definido antes dele")
    endif()
    if(tipo_de_ligacao STREQUAL "ESTATICA")
      target_link_libraries("${alvo}" PUBLIC "${destino}")
    elseif(tipo_de_ligacao STREQUAL "INTEIRA")
      get_target_property(tipo "${alvo}" TYPE)
      if(tipo STREQUAL "STATIC_LIBRARY")
        target_link_libraries("${alvo}" PUBLIC "${destino}")
      else()
        target_link_libraries("${alvo}" PRIVATE "$<LINK_LIBRARY:WHOLE_ARCHIVE,${destino}>")
        target_link_libraries("${alvo}" INTERFACE "${destino}")
      endif()
    else()
      target_link_libraries("${alvo}" ${tipo_de_ligacao} "${destino}")
    endif()
  endforeach()
endfunction()

# aosp_registrar_gerado(MODULO nome [ARQUIVOS ...] [CABECALHOS dir] [ALVO alvo]): registra o que um
# módulo gerador do AOSP (genrule, gensrcs) produz: fontes a compilar e/ou um diretório de
# cabeçalhos, mais o alvo do CMake que os produz.
function(aosp_registrar_gerado)
  cmake_parse_arguments(A "" "MODULO;CABECALHOS;ALVO" "ARQUIVOS" ${ARGN})
  set_property(GLOBAL PROPERTY "AOSP_GERADO_${A_MODULO}" "${A_ARQUIVOS}")
  set_property(GLOBAL PROPERTY "AOSP_GERADO_CABECALHOS_${A_MODULO}" "${A_CABECALHOS}")
  set_property(GLOBAL PROPERTY "AOSP_GERADO_ALVO_${A_MODULO}" "${A_ALVO}")
endfunction()

function(_aosp_usar_gerado alvo modulo gerado tipo)
  get_property(definido GLOBAL PROPERTY "AOSP_GERADO_${gerado}" SET)
  if(NOT definido)
    if(gerado IN_LIST AOSP_GERADOS_FORA)
      return()
    endif()
    message(FATAL_ERROR "${modulo}: ${tipo} gerada ${gerado} sem regra no CMake")
  endif()
  get_property(arquivos GLOBAL PROPERTY "AOSP_GERADO_${gerado}")
  get_property(cabecalhos GLOBAL PROPERTY "AOSP_GERADO_CABECALHOS_${gerado}")
  get_property(gerador GLOBAL PROPERTY "AOSP_GERADO_ALVO_${gerado}")
  if(arquivos)
    target_sources("${alvo}" PRIVATE ${arquivos})
  endif()
  if(cabecalhos)
    target_include_directories("${alvo}" PUBLIC "${cabecalhos}")
  endif()
  if(gerador)
    add_dependencies("${alvo}" "${gerador}")
  endif()
endfunction()

# aosp_cabecalhos(MODULO nome [SO_PROPRIOS]): biblioteca só de cabeçalhos (cc_library_headers).
# SO_PROPRIOS usa só os diretórios que o próprio módulo exporta, sem os das dependências: serve
# para usar os cabeçalhos de uma biblioteca que não é compilada aqui.
function(aosp_cabecalhos)
  cmake_parse_arguments(A "SO_PROPRIOS" "MODULO" "" ${ARGN})
  _aosp_alvo_da_dependencia(alvo "${A_MODULO}")
  _aosp_ler_modulo(P "${A_MODULO}" static)
  add_library("${alvo}" INTERFACE)
  foreach(dir IN LISTS P_EXPORT_INCLUDE_DIRS P_EXPORT_SYSTEM_INCLUDE_DIRS)
    target_include_directories("${alvo}" INTERFACE "${AOSP_FONTES}/${P_DIRETORIO}/${dir}")
  endforeach()
  if(A_SO_PROPRIOS)
    return()
  endif()
  _aosp_ligar("${alvo}" "${A_MODULO}" INTERFACE ${P_HEADER_LIBS})
  # Bibliotecas citadas por um módulo só de cabeçalhos entram pelos cabeçalhos que exportam, sem
  # ligação: quem liga é o módulo que usa a biblioteca.
  foreach(dependencia IN LISTS P_SHARED_LIBS P_STATIC_LIBS P_WHOLE_STATIC_LIBS)
    _aosp_alvo_da_dependencia(destino "${dependencia}")
    if(NOT TARGET "${destino}")
      message(FATAL_ERROR "${A_MODULO} depende de ${dependencia}, sem alvo definido antes dele")
    endif()
    target_include_directories("${alvo}" INTERFACE
      "$<TARGET_PROPERTY:${destino},INTERFACE_INCLUDE_DIRECTORIES>")
  endforeach()
  foreach(gerado IN LISTS P_GENERATED_HEADERS)
    get_property(cabecalhos GLOBAL PROPERTY "AOSP_GERADO_CABECALHOS_${gerado}")
    get_property(gerador GLOBAL PROPERTY "AOSP_GERADO_ALVO_${gerado}")
    if(NOT cabecalhos)
      message(FATAL_ERROR "${A_MODULO}: cabeçalho gerado ${gerado} sem regra no CMake")
    endif()
    target_include_directories("${alvo}" INTERFACE "${cabecalhos}")
    if(gerador)
      add_dependencies("${alvo}" "${gerador}")
    endif()
  endforeach()
endfunction()

# aosp_biblioteca(MODULO nome TIPO STATIC|SHARED|OBJECT|EXECUTABLE [ARQUIVO nome] [OPCOES ...]
#                 [FONTES ...] [HABILITAR_DARWIN motivo] [SEM_FONTES arquivo...]
#                 [SO_FONTES arquivo...] [SEM_DEPENDENCIAS modulo...]
#                 [INTEIRAS_DINAMICAS modulo...] [MONTAGEM_MACHO] [VARIANTE_ESTATICA]
#                 [DIRETORIO_COM_ASPAS]): biblioteca ou executável de um módulo dos Android.bp.
# VARIANTE_ESTATICA cria a variante estática de um módulo que também sai dinâmico (alvo com sufixo
# _estatica), usada por quem o pede em static_libs ou whole_static_libs. ARQUIVO
# troca o nome do arquivo gerado (sem o prefixo "lib"). MONTAGEM_MACHO liga a montagem (.S)
# escrita para ELF com os apelidos de símbolo do Mach-O (ferramentas/simbolos_macho.py). OPCOES
# são opções da família do módulo (as globais do ART) ou do próprio módulo no macOS, postas depois
# das globais do Soong; FONTES acrescenta fontes que não estão no Android.bp. HABILITAR_DARWIN
# compila um módulo que os Android.bp desligam para darwin e exige o motivo. SEM_FONTES tira fontes (relativas
# à raiz do AOSP) que o módulo lista e que não compilam no macOS; o motivo fica junto da chamada.
# DIRETORIO_COM_ASPAS põe o diretório do módulo só na busca de #include com aspas (-iquote): no
# APFS sem distinção de caixa, um cabeçalho do módulo pode tomar o lugar de um do sistema.
# SO_FONTES compila só as fontes listadas, cada uma presente na lista do módulo, e nenhuma fonte
# gerada: serve a um módulo de que o Runtime usa uma parte. SEM_DEPENDENCIAS tira dependências do
# módulo que a parte usada não pede; o motivo fica junto da chamada.
# Fontes geradas (`:modulo` em srcs, `generated_sources`, `generated_headers`) precisam ter sido
# registradas antes com aosp_registrar_gerado, ou estar em AOSP_GERADOS_FORA.
function(aosp_biblioteca)
  cmake_parse_arguments(A "MONTAGEM_MACHO;VARIANTE_ESTATICA;DIRETORIO_COM_ASPAS"
    "MODULO;TIPO;HABILITAR_DARWIN;ARQUIVO"
    "OPCOES;FONTES;SEM_FONTES;SO_FONTES;SEM_DEPENDENCIAS;INTEIRAS_DINAMICAS" ${ARGN})
  if(A_TIPO STREQUAL "SHARED")
    set(variante shared)
  else()
    set(variante static)
  endif()
  _aosp_alvo_da_dependencia(alvo "${A_MODULO}")
  if(A_VARIANTE_ESTATICA)
    set(alvo "${alvo}_estatica")
  endif()
  _aosp_ler_modulo(P "${A_MODULO}" "${variante}")
  if(P_ENABLED STREQUAL "false" AND NOT A_HABILITAR_DARWIN)
    message(FATAL_ERROR "${A_MODULO} está desligado para darwin nos Android.bp")
  endif()
  set(base "${AOSP_FONTES}/${P_DIRETORIO}")
  set(fontes)
  if(A_SO_FONTES)
    foreach(fonte IN LISTS A_SO_FONTES)
      if(NOT fonte IN_LIST P_SRCS)
        message(FATAL_ERROR "${A_MODULO}: ${fonte} não está nas fontes do módulo")
      endif()
      list(APPEND fontes "${AOSP_FONTES}/${fonte}")
    endforeach()
    set(P_SRCS_GERADAS)
    set(P_GENERATED_SOURCES)
  else()
    foreach(fonte IN LISTS P_SRCS)
      if(NOT fonte IN_LIST A_SEM_FONTES)
        list(APPEND fontes "${AOSP_FONTES}/${fonte}")
      endif()
    endforeach()
  endif()
  foreach(dependencia IN LISTS A_SEM_DEPENDENCIAS)
    if(NOT dependencia IN_LIST P_HEADER_LIBS AND NOT dependencia IN_LIST P_STATIC_LIBS
        AND NOT dependencia IN_LIST P_SHARED_LIBS AND NOT dependencia IN_LIST P_WHOLE_STATIC_LIBS)
      message(FATAL_ERROR "${A_MODULO}: ${dependencia} não é dependência do módulo")
    endif()
  endforeach()
  foreach(campo IN ITEMS HEADER_LIBS STATIC_LIBS SHARED_LIBS WHOLE_STATIC_LIBS)
    if(P_${campo} AND A_SEM_DEPENDENCIAS)
      list(REMOVE_ITEM P_${campo} ${A_SEM_DEPENDENCIAS})
    endif()
  endforeach()
  list(APPEND fontes ${A_FONTES})
  # Um .sysprop nas fontes passa pelo gerador da API C++ (ferramentas/sysprop.py), como no Soong:
  # o fonte gerado entra no módulo e o cabeçalho fica visível a ele.
  set(pastas_de_sysprop)
  foreach(fonte IN LISTS fontes)
    if(fonte MATCHES "\\.sysprop$")
      get_filename_component(nome "${fonte}" NAME)
      set(pasta "${AOSP_GERADO}/sysprop/${A_MODULO}")
      add_custom_command(
        OUTPUT "${pasta}/include/${nome}.h" "${pasta}/${nome}.cpp"
        COMMAND "${PYTHON}" -I "${FERRAMENTAS}/sysprop.py" "${fonte}" "${pasta}/include"
          "${pasta}/${nome}.cpp"
        DEPENDS "${fonte}" "${FERRAMENTAS}/sysprop.py"
        COMMENT "sysprop ${nome}"
        VERBATIM)
      list(REMOVE_ITEM fontes "${fonte}")
      list(APPEND fontes "${pasta}/${nome}.cpp" "${pasta}/include/${nome}.h")
      list(APPEND pastas_de_sysprop "${pasta}/include")
    endif()
  endforeach()
  set(montagem)
  set(montagem_gerada)
  if(A_MONTAGEM_MACHO)
    foreach(fonte IN LISTS fontes)
      if(fonte MATCHES "\\.S$")
        list(APPEND montagem "${fonte}")
      endif()
    endforeach()
    if(montagem)
      list(REMOVE_ITEM fontes ${montagem})
    endif()
    # A montagem gerada já sai no formato do Mach-O e entra na mesma biblioteca de objetos.
    foreach(gerado IN LISTS P_SRCS_GERADAS)
      get_property(arquivos GLOBAL PROPERTY "AOSP_GERADO_${gerado}")
      if(arquivos MATCHES "\\.S$")
        list(APPEND montagem_gerada ${arquivos})
        list(REMOVE_ITEM P_SRCS_GERADAS "${gerado}")
      endif()
    endforeach()
  endif()
  if(NOT fontes AND NOT P_SRCS_GERADAS AND NOT P_GENERATED_SOURCES)
    # Módulo feito só de whole_static_libs (o libicu do hospedeiro): o CMake exige um fonte.
    set(vazio "${AOSP_GERADO}/vazio.c")
    if(NOT EXISTS "${vazio}")
      file(WRITE "${vazio}" "")
    endif()
    list(APPEND fontes "${vazio}")
  endif()
  if(A_TIPO STREQUAL "EXECUTABLE")
    add_executable("${alvo}" ${fontes})
    set_target_properties("${alvo}" PROPERTIES OUTPUT_NAME "${A_MODULO}")
  else()
    add_library("${alvo}" ${A_TIPO} ${fontes})
    # O CMake põe o prefixo "lib"; o nome do arquivo fica igual ao do AOSP (libartbase.dylib), que
    # o próprio ART procura por nome (globals_unix.cc).
    if(A_ARQUIVO)
      set(nome_do_arquivo "${A_ARQUIVO}")
    else()
      string(REGEX REPLACE "^lib" "" nome_do_arquivo "${A_MODULO}")
    endif()
    set_target_properties("${alvo}" PROPERTIES OUTPUT_NAME "${nome_do_arquivo}")
  endif()
  if(pastas_de_sysprop)
    target_include_directories("${alvo}" PRIVATE ${pastas_de_sysprop})
  endif()
  if(A_TIPO STREQUAL "SHARED" OR A_TIPO STREQUAL "EXECUTABLE")
    # A libc de fachada (ADR 0012), em toda imagem ligada.
    target_link_libraries("${alvo}" PRIVATE libc_de_fachada host)
  endif()
  if(NOT A_TIPO STREQUAL "STATIC")
    # O CMake repete bibliotecas estáticas na linha de ligação para resolver dependências entre
    # elas; o ld da Apple avisa a cada repetição.
    target_link_options("${alvo}" PRIVATE "-Wl,-no_warn_duplicate_libraries")
  endif()
  foreach(gerado IN LISTS P_SRCS_GERADAS P_GENERATED_SOURCES)
    _aosp_usar_gerado("${alvo}" "${A_MODULO}" "${gerado}" fonte)
  endforeach()
  foreach(gerado IN LISTS P_GENERATED_HEADERS)
    _aosp_usar_gerado("${alvo}" "${A_MODULO}" "${gerado}" "cabeçalho")
  endforeach()
  foreach(campo IN ITEMS CFLAGS CPPFLAGS CONLYFLAGS)
    if(P_${campo})
      list(REMOVE_ITEM P_${campo} ${AOSP_OPCOES_DESCONHECIDAS_DO_CLANG})
    endif()
  endforeach()
  # c_std e cpp_std trocam o padrão de linguagem do módulo ("c99", "gnu++17").
  if(P_C_STD)
    if(NOT P_C_STD MATCHES "^(c|gnu)(99|11|17|23)$")
      message(FATAL_ERROR "${A_MODULO}: c_std ${P_C_STD} sem correspondência no CMake")
    endif()
    set_target_properties("${alvo}" PROPERTIES C_STANDARD "${CMAKE_MATCH_2}")
    if(CMAKE_MATCH_1 STREQUAL "c")
      set_target_properties("${alvo}" PROPERTIES C_EXTENSIONS OFF)
    endif()
  endif()
  if(P_CPP_STD STREQUAL "experimental")
    # O padrão experimental do Soong (ExperimentalCppStdVersion em build/soong/cc/config/global.go,
    # na tag android-16.0.0_r4, lido no gitiles).
    set(P_CPP_STD "gnu++2b")
  endif()
  if(P_CPP_STD)
    # "2b" é o nome do C++23 antes de a norma sair.
    if(NOT P_CPP_STD MATCHES "^(c|gnu)\\+\\+(11|14|17|20|23|2b)$")
      message(FATAL_ERROR "${A_MODULO}: cpp_std ${P_CPP_STD} sem correspondência no CMake")
    endif()
    string(REPLACE "2b" "23" versao_cpp "${CMAKE_MATCH_2}")
    set_target_properties("${alvo}" PROPERTIES CXX_STANDARD "${versao_cpp}")
    if(CMAKE_MATCH_1 STREQUAL "c")
      set_target_properties("${alvo}" PROPERTIES CXX_EXTENSIONS OFF)
    endif()
  endif()
  # Como no Soong (build/soong/cc/compiler.go): código de terceiros (external/) recebe os avisos
  # de terceiros, e o resto, -DANDROID_STRICT; C++ sai sem RTTI, a menos que o módulo peça (rtti).
  set(terceiros)
  set(terceiros_por_ultimo)
  set(estrito -DANDROID_STRICT)
  if(P_DIRETORIO MATCHES "^external/")
    set(terceiros ${AVISOS_DE_TERCEIROS})
    set(terceiros_por_ultimo ${AVISOS_DE_TERCEIROS_POR_ULTIMO})
    set(estrito)
  endif()
  if(P_RTTI STREQUAL "true")
    set(rtti -frtti)
  else()
    set(rtti -fno-rtti)
  endif()
  target_compile_options("${alvo}" PRIVATE
    "$<$<COMPILE_LANGUAGE:C,CXX>:${OPCOES_DO_HOSPEDEIRO}>"
    "$<$<COMPILE_LANGUAGE:C,CXX>:${OPCOES_GLOBAIS_DO_SOONG}>"
    "$<$<COMPILE_LANGUAGE:ASM>:${OPCOES_DE_MONTAGEM_DO_SOONG}>"
    "$<$<COMPILE_LANGUAGE:C,CXX>:${terceiros}>"
    "$<$<COMPILE_LANGUAGE:C,CXX>:${estrito}>"
    ${A_OPCOES}
    "$<$<COMPILE_LANGUAGE:C,CXX>:${P_CFLAGS}>"
    "$<$<COMPILE_LANGUAGE:CXX>:${P_CPPFLAGS}>"
    "$<$<COMPILE_LANGUAGE:CXX>:${rtti}>"
    "$<$<COMPILE_LANGUAGE:C>:${P_CONLYFLAGS}>"
    "$<$<COMPILE_LANGUAGE:ASM>:${P_ASFLAGS}>"
    "$<$<COMPILE_LANGUAGE:C,CXX>:${AVISOS_DESLIGADOS_PELO_SOONG}>"
    "$<$<COMPILE_LANGUAGE:C,CXX>:${terceiros_por_ultimo}>")
  if(A_DIRETORIO_COM_ASPAS)
    target_compile_options("${alvo}" PRIVATE "SHELL:-iquote \"${base}\"")
  else()
    target_include_directories("${alvo}" PRIVATE "${base}")
  endif()
  foreach(dir IN LISTS P_LOCAL_INCLUDE_DIRS)
    target_include_directories("${alvo}" PRIVATE "${base}/${dir}")
  endforeach()
  foreach(dir IN LISTS P_INCLUDE_DIRS)
    target_include_directories("${alvo}" PRIVATE "${AOSP_FONTES}/${dir}")
  endforeach()
  foreach(dir IN LISTS P_EXPORT_INCLUDE_DIRS P_EXPORT_SYSTEM_INCLUDE_DIRS)
    target_include_directories("${alvo}" PUBLIC "${base}/${dir}")
  endforeach()
  foreach(dir IN LISTS AOSP_INCLUSOES_GLOBAIS)
    target_compile_options("${alvo}" PRIVATE "SHELL:-I \"${AOSP_FONTES}/${dir}\"")
  endforeach()
  # Como no Soong, os cabeçalhos de header_libs só passam a quem usa o módulo se ele os reexporta
  # (export_header_lib_headers).
  set(cabecalhos_proprios ${P_HEADER_LIBS})
  if(cabecalhos_proprios AND P_EXPORT_HEADER_LIB_HEADERS)
    list(REMOVE_ITEM cabecalhos_proprios ${P_EXPORT_HEADER_LIB_HEADERS})
  endif()
  set(cabecalhos_exportados ${P_HEADER_LIBS})
  if(cabecalhos_exportados AND cabecalhos_proprios)
    list(REMOVE_ITEM cabecalhos_exportados ${cabecalhos_proprios})
  endif()
  _aosp_ligar("${alvo}" "${A_MODULO}" PRIVATE ${cabecalhos_proprios})
  _aosp_ligar("${alvo}" "${A_MODULO}" PUBLIC ${cabecalhos_exportados})
  _aosp_ligar("${alvo}" "${A_MODULO}" ESTATICA ${P_STATIC_LIBS})
  _aosp_ligar("${alvo}" "${A_MODULO}" PUBLIC ${P_SHARED_LIBS})
  # INTEIRAS_DINAMICAS liga dinâmicas bibliotecas que o módulo pede em whole_static_libs, quando
  # uma cópia própria delas no módulo daria um segundo estado global no processo; o motivo fica
  # junto da chamada.
  set(inteiras ${P_WHOLE_STATIC_LIBS})
  if(A_INTEIRAS_DINAMICAS)
    list(REMOVE_ITEM inteiras ${A_INTEIRAS_DINAMICAS})
    _aosp_ligar("${alvo}" "${A_MODULO}" PUBLIC ${A_INTEIRAS_DINAMICAS})
  endif()
  _aosp_ligar("${alvo}" "${A_MODULO}" INTEIRA ${inteiras})
  if(montagem)
    _aosp_montagem_macho("${alvo}" "${P_DIRETORIO}" "${montagem}" "${montagem_gerada}")
  endif()
endfunction()

# A montagem do diretório do módulo é copiada com os rótulos locais do Mach-O
# (ferramentas/montagem_macho.py) e compilada numa biblioteca de objetos com as mesmas opções e
# inclusões do alvo, com o espelho na frente; os objetos entram no alvo, e o arquivo de apelidos
# gerado deles entra na ligação. `gerada` é a montagem que um gerador já deixou nesse formato.
function(_aosp_montagem_macho alvo diretorio montagem gerada)
  set(origem "${AOSP_FONTES}/${diretorio}")
  set(espelho "${AOSP_GERADO}/montagem_macho/${diretorio}")
  file(GLOB_RECURSE todos_os_s CONFIGURE_DEPENDS "${origem}/*.S" "${origem}/*.h")
  set(copias)
  foreach(arquivo IN LISTS montagem)
    file(RELATIVE_PATH relativo "${origem}" "${arquivo}")
    if(relativo MATCHES "^\\.\\.")
      message(FATAL_ERROR "${alvo}: montagem fora de ${diretorio}: ${arquivo}")
    endif()
    list(APPEND copias "${espelho}/${relativo}")
  endforeach()
  set(carimbo "${espelho}.carimbo")
  add_custom_command(
    OUTPUT ${copias} "${carimbo}"
    COMMAND "${PYTHON}" -I "${FERRAMENTAS}/montagem_macho.py" "${origem}" "${espelho}" "${carimbo}"
    DEPENDS "${FERRAMENTAS}/montagem_macho.py" ${todos_os_s}
    COMMENT "montagem de ${diretorio} com rótulos do Mach-O"
    VERBATIM)
  set(objetos "${alvo}_montagem")
  add_library("${objetos}" OBJECT ${copias} ${gerada})
  target_include_directories("${objetos}" BEFORE PRIVATE "${espelho}")
  target_include_directories("${objetos}" PRIVATE
    "$<TARGET_PROPERTY:${alvo},INCLUDE_DIRECTORIES>")
  target_compile_options("${objetos}" PRIVATE "$<TARGET_PROPERTY:${alvo},COMPILE_OPTIONS>")
  target_compile_definitions("${objetos}" PRIVATE
    "$<TARGET_PROPERTY:${alvo},COMPILE_DEFINITIONS>")
  get_target_property(bibliotecas "${alvo}" LINK_LIBRARIES)
  if(bibliotecas)
    target_link_libraries("${objetos}" PRIVATE ${bibliotecas})
  endif()
  get_target_property(dependencias "${alvo}" MANUALLY_ADDED_DEPENDENCIES)
  if(dependencias)
    add_dependencies("${objetos}" ${dependencias})
  endif()
  set(apelidos "${AOSP_GERADO}/apelidos/${alvo}.rsp")
  add_custom_command(
    OUTPUT "${apelidos}"
    COMMAND "${PYTHON}" -I "${FERRAMENTAS}/simbolos_macho.py" "${apelidos}"
      "$<TARGET_OBJECTS:${objetos}>"
    DEPENDS "${FERRAMENTAS}/simbolos_macho.py" "$<TARGET_OBJECTS:${objetos}>"
    COMMAND_EXPAND_LISTS
    COMMENT "apelidos Mach-O da montagem de ${alvo}"
    VERBATIM)
  add_custom_target("${alvo}_apelidos" DEPENDS "${apelidos}")
  add_dependencies("${alvo}" "${alvo}_apelidos")
  target_sources("${alvo}" PRIVATE "$<TARGET_OBJECTS:${objetos}>")
  target_link_options("${alvo}" PRIVATE "@${apelidos}")
  set_property(TARGET "${alvo}" APPEND PROPERTY LINK_DEPENDS "${apelidos}")
endfunction()

# aosp_flags_aconfig(ALVO nome DECLARACOES arquivo): biblioteca estática com o código C++ das
# flags de um pacote, gerado por aconfig.py com os valores da cadeia de release AOSP_RELEASE.
function(aosp_flags_aconfig)
  cmake_parse_arguments(A "" "MODULO;DECLARACOES;PACOTE" "" ${ARGN})
  _aosp_alvo_da_dependencia(alvo "${A_MODULO}")
  string(REPLACE "." "_" base "${A_PACOTE}")
  set(saida "${AOSP_GERADO}/aconfig/${A_MODULO}")
  set(valores)
  set(diretorios)
  foreach(release IN LISTS AOSP_RELEASE)
    set(diretorio "${AOSP_FONTES}/build/release/aconfig/${release}/${A_PACOTE}")
    list(APPEND valores --valores "${diretorio}")
    if(IS_DIRECTORY "${diretorio}")
      file(GLOB arquivos "${diretorio}/*.textproto")
      list(APPEND diretorios ${arquivos})
    endif()
  endforeach()
  add_custom_command(
    OUTPUT "${saida}/${base}.h" "${saida}/${base}.cc"
    COMMAND "${PYTHON}" -I "${FERRAMENTAS}/aconfig.py" cc
      --declaracoes "${AOSP_FONTES}/${A_DECLARACOES}" ${valores} --saida "${saida}"
    DEPENDS "${FERRAMENTAS}/aconfig.py" "${AOSP_FONTES}/${A_DECLARACOES}" ${diretorios}
    COMMENT "aconfig: ${A_PACOTE}"
    VERBATIM)
  add_library("${alvo}" STATIC "${saida}/${base}.cc" "${saida}/${base}.h")
  string(REGEX REPLACE "^lib" "" nome_do_arquivo "${A_MODULO}")
  set_target_properties("${alvo}" PROPERTIES OUTPUT_NAME "${nome_do_arquivo}")
  target_include_directories("${alvo}" PUBLIC "${saida}")
endfunction()

# aosp_operator_out(MODULO nome): gera o operator<< dos enums dos cabeçalhos de um gensrcs
# *_operator_srcs do ART com art/tools/generate_operator_out.py, com os cabeçalhos e o prefixo que
# o próprio módulo declara, e registra os arquivos como a fonte gerada `nome`.
function(aosp_operator_out)
  cmake_parse_arguments(A "" "MODULO" "" ${ARGN})
  _aosp_ler_modulo(P "${A_MODULO}" static)
  set(gerados)
  foreach(cabecalho IN LISTS P_SRCS)
    string(REGEX REPLACE "\\.h$" ".operator_out.cc" nome "${cabecalho}")
    set(saida "${AOSP_GERADO}/operator_out/${nome}")
    add_custom_command(
      OUTPUT "${saida}"
      COMMAND "${PYTHON}" -I "${FERRAMENTAS}/para_arquivo.py" "${saida}"
        "${PYTHON}" -I "${AOSP_FONTES}/art/tools/generate_operator_out.py"
        "${P_DIRETORIO}" "${cabecalho}"
      WORKING_DIRECTORY "${AOSP_FONTES}"
      DEPENDS "${FERRAMENTAS}/para_arquivo.py"
        "${AOSP_FONTES}/art/tools/generate_operator_out.py"
        "${AOSP_FONTES}/${cabecalho}"
      COMMENT "operator_out: ${cabecalho}"
      VERBATIM)
    list(APPEND gerados "${saida}")
  endforeach()
  aosp_registrar_gerado(MODULO "${A_MODULO}" ARQUIVOS ${gerados})
endfunction()
