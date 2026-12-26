# Compiled shaders of a large game do not fit in the default gigabyte, and compiling again stutters
export MESA_SHADER_CACHE_MAX_SIZE=10G __GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1
