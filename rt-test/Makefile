# Tests of the exact_rt core on the Mac. `make test` builds route_check,
# ext_check and data_check with AddressSanitizer and UBSan, runs Exact's
# route corpus through route_check (tools/route_corpus.py), runs ext_check
# (how the runtime binds host extensions, on the level app's tables), and
# runs data_check (`data-*` props, on the marks app in marks/), lookup_check
# (resources with arguments, on the lookup app in lookup/), anim_check (CSS
# animations, on the anim app in anim/), task_check (gated tasks, on the tasks
# app in tasks/), option_check (optional unwrapping and a row's index, on the
# options app in options/), list_check (`map` and `filter`, on the lists app in
# lists/) and stdlib_check (the pure standard functions, on the stdlib app in
# stdlib/, against the values Exact's own runner gives). EXACT is
# Exact's checkout (the `exact` submodule).
EXACT ?= ../exact

CXX := clang++
WARN := -Wall -Wextra -Wpedantic -Wshadow -Werror
CXXFLAGS := -std=c++17 $(WARN) -I../rt/src
SAN := -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -fno-sanitize-recover=all

ROUTE := route_check.cpp ../rt/src/rt_route.cpp
CORE := $(wildcard ../rt/src/*.cpp)
LEVEL := ../apps/level/cpp
EXT := ext_check.cpp $(LEVEL)/app_gen.cpp $(CORE)
DATA := data_check.cpp marks/app_gen.cpp $(CORE)
LOOKUP := lookup_check.cpp lookup/app_gen.cpp $(CORE)
ANIM := anim_check.cpp anim/app_gen.cpp $(CORE)
TASK := task_check.cpp tasks/app_gen.cpp $(CORE)
OPTION := option_check.cpp options/app_gen.cpp $(CORE)
LIST := list_check.cpp lists/app_gen.cpp $(CORE)
STDLIB := stdlib_check.cpp stdlib/app_gen.cpp $(CORE)

all: build/route_check build/ext_check build/data_check build/lookup_check build/anim_check build/task_check build/option_check build/list_check build/stdlib_check

build/route_check: $(ROUTE) ../rt/src/rt_route.h | build
	$(CXX) $(CXXFLAGS) -O2 $(ROUTE) -o $@

build/route_check-san: $(ROUTE) ../rt/src/rt_route.h | build
	$(CXX) $(CXXFLAGS) $(SAN) $(ROUTE) -o $@

build/ext_check: $(EXT) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) $(LEVEL)/ext_attitude.h | build
	$(CXX) $(CXXFLAGS) -I$(LEVEL) -O2 $(EXT) -o $@

build/ext_check-san: $(EXT) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) $(LEVEL)/ext_attitude.h | build
	$(CXX) $(CXXFLAGS) -I$(LEVEL) $(SAN) $(EXT) -o $@

build/data_check: $(DATA) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) marks/ext_marks.h | build
	$(CXX) $(CXXFLAGS) -Imarks -O2 $(DATA) -o $@

build/data_check-san: $(DATA) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) marks/ext_marks.h | build
	$(CXX) $(CXXFLAGS) -Imarks $(SAN) $(DATA) -o $@

build/lookup_check: $(LOOKUP) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) lookup/ext_lookup.h | build
	$(CXX) $(CXXFLAGS) -Ilookup -O2 $(LOOKUP) -o $@

build/lookup_check-san: $(LOOKUP) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) lookup/ext_lookup.h | build
	$(CXX) $(CXXFLAGS) -Ilookup $(SAN) $(LOOKUP) -o $@

build/anim_check: $(ANIM) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) anim/reference.h | build
	$(CXX) $(CXXFLAGS) -Ianim -O2 $(ANIM) -o $@

build/anim_check-san: $(ANIM) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) anim/reference.h | build
	$(CXX) $(CXXFLAGS) -Ianim $(SAN) $(ANIM) -o $@

build/task_check: $(TASK) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) | build
	$(CXX) $(CXXFLAGS) -O2 $(TASK) -o $@

build/task_check-san: $(TASK) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) | build
	$(CXX) $(CXXFLAGS) $(SAN) $(TASK) -o $@

build/option_check: $(OPTION) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) | build
	$(CXX) $(CXXFLAGS) -O2 $(OPTION) -o $@

build/option_check-san: $(OPTION) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) | build
	$(CXX) $(CXXFLAGS) $(SAN) $(OPTION) -o $@

build/list_check: $(LIST) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) | build
	$(CXX) $(CXXFLAGS) -O2 $(LIST) -o $@

build/list_check-san: $(LIST) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) | build
	$(CXX) $(CXXFLAGS) $(SAN) $(LIST) -o $@

build/stdlib_check: $(STDLIB) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) | build
	$(CXX) $(CXXFLAGS) -O2 $(STDLIB) -o $@

build/stdlib_check-san: $(STDLIB) $(wildcard ../rt/src/*.h ../rt/src/*.hpp) | build
	$(CXX) $(CXXFLAGS) $(SAN) $(STDLIB) -o $@

test: build/route_check-san build/ext_check-san build/data_check-san build/lookup_check-san build/anim_check-san build/task_check-san build/option_check-san build/list_check-san build/stdlib_check-san
	python3 -I ../tools/route_corpus.py build/route_check-san $(EXACT)/route/tests/corpus.json
	build/ext_check-san
	build/data_check-san
	build/lookup_check-san
	build/anim_check-san
	build/task_check-san
	build/option_check-san
	build/list_check-san
	build/stdlib_check-san

build:
	mkdir -p build

.PHONY: all test
