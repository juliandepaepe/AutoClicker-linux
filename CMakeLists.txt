cmake_minimum_required(VERSION 3.21)
project(AutoClicker VERSION 1.0.1 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_CXX_FLAGS_RELEASE "-O2 -DNDEBUG")

find_package(Qt6 REQUIRED COMPONENTS Widgets DBus)
find_package(X11 REQUIRED)

add_compile_options(-march=x86-64 -mtune=generic -Wall -Wextra)

add_executable(autoclicker
    src/main.cpp
    src/MainWindow.h src/MainWindow.cpp
    src/Clicker.h src/Clicker.cpp
    src/Settings.h src/Settings.cpp
    src/Log.h src/Log.cpp
    src/Diag.h src/Diag.cpp
    src/backend/InputBackend.h src/backend/HotkeyBackend.h
    src/backend/PortalCommon.h src/backend/PortalCommon.cpp
    src/backend/PortalInput.h src/backend/PortalInput.cpp
    src/backend/PortalHotkey.h src/backend/PortalHotkey.cpp
    src/backend/XTestInput.h src/backend/XTestInput.cpp
    src/backend/X11Hotkey.h src/backend/X11Hotkey.cpp
)
target_include_directories(autoclicker PRIVATE src)
target_link_libraries(autoclicker PRIVATE Qt6::Widgets Qt6::DBus X11::X11 X11::Xtst)

install(TARGETS autoclicker RUNTIME DESTINATION bin)
install(FILES packaging/io.autoclicker.AutoClicker.desktop DESTINATION share/applications)
install(FILES packaging/autoclicker.svg DESTINATION share/icons/hicolor/scalable/apps)

# Safe click target for testing; not installed into the AppImage.
add_executable(clicktest tools/clicktest/main.cpp)
target_link_libraries(clicktest PRIVATE Qt6::Widgets)
