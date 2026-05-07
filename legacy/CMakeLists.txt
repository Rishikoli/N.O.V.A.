cmake_minimum_required(VERSION 3.20)
project(NOVA VERSION 1.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

option(NOVA_ENABLE_GRAPHICS "Enable OpenGL Graphics via GLFW" OFF)

# Fetch Dependencies
include(FetchContent)

# GLM
FetchContent_Declare(
    glm
    GIT_REPOSITORY https://github.com/g-truc/glm.git
    GIT_TAG        0.9.9.8
)
FetchContent_MakeAvailable(glm)

# nlohmann/json
FetchContent_Declare(
    json
    GIT_REPOSITORY https://github.com/nlohmann/json.git
    GIT_TAG        v3.11.3
)
FetchContent_MakeAvailable(json)

if(NOVA_ENABLE_GRAPHICS)
    # GLFW
    set(GLFW_BUILD_DOCS OFF CACHE BOOL "" FORCE)
    set(GLFW_BUILD_TESTS OFF CACHE BOOL "" FORCE)
    set(GLFW_BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
    set(GLFW_BUILD_WAYLAND OFF CACHE BOOL "" FORCE)
    FetchContent_Declare(
        glfw
        GIT_REPOSITORY https://github.com/glfw/glfw.git
        GIT_TAG        3.4
    )
    FetchContent_MakeAvailable(glfw)

    # OpenGL
    find_package(OpenGL REQUIRED)
endif()

# Add Source Files
file(GLOB_RECURSE SRC_FILES "src/*.cpp")

add_executable(nova ${SRC_FILES})

# Include Directories
target_include_directories(nova PRIVATE src)

# Link Libraries
target_link_libraries(nova PRIVATE
    glm::glm
    nlohmann_json::nlohmann_json
    pthread
    dl
)

if(NOVA_ENABLE_GRAPHICS)
    target_link_libraries(nova PRIVATE glfw OpenGL::GL)
    target_compile_definitions(nova PRIVATE NOVA_ENABLE_GRAPHICS)
endif()

# Compiler Flags
if(CMAKE_CXX_COMPILER_ID MATCHES "Clang|GNU")
    target_compile_options(nova PRIVATE -Wall -Wextra -Wpedantic -O3)
endif()
