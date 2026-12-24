# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

add_library(exemplo STATIC exemplo.cc)
target_include_directories(exemplo PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(exemplo_teste exemplo_teste.cc)
target_link_libraries(exemplo_teste PRIVATE exemplo)
add_test(NAME exemplo_teste COMMAND exemplo_teste)
