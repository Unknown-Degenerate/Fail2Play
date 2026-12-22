CC ?= cc
CFLAGS ?= -O2 -g
CPPFLAGS += -Isrc -I$(BUILD)
PYTHON ?= python3
CATALOG = ../../src/games/the_counter
SOURCES = src/main.c src/paddle.c src/counter.c src/crossing.c src/tarpit.c src/tarpit_defense.c src/bricks.c src/invaders.c src/rogue.c src/depths.c
HEADERS = src/paddle.h src/counter.h src/crossing.h src/move.h src/tarpit.h src/tarpit_defense.h src/bricks.h src/invaders.h src/rogue.h src/depths.h
LDLIBS += -lm
WARN = -ffp-contract=off -std=c11 -Wall -Wextra -Wpedantic -Werror
BUILD ?= build
EXEEXT ?=

.PHONY: all test clean
all: $(BUILD)/fail2play$(EXEEXT)

$(BUILD):
	mkdir -p "$@"

$(BUILD)/counter-levels.h: $(CATALOG)/levels.txt tests/gen_levels.py | $(BUILD)
	$(PYTHON) tests/gen_levels.py "$<" "$@"

$(BUILD)/bricks-levels.h: ../../src/games/brute_force_bricks/model.rs tests/gen_bricks_levels.py | $(BUILD)
	$(PYTHON) tests/gen_bricks_levels.py "$<" "$@"

$(BUILD)/fail2play$(EXEEXT): $(SOURCES) $(HEADERS) $(BUILD)/counter-levels.h $(BUILD)/bricks-levels.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) $(SOURCES) -o "$@" $(LDLIBS)

$(BUILD)/counter-test$(EXEEXT): tests/counter_test.c src/counter.c src/counter.h src/move.h $(BUILD)/counter-levels.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/counter_test.c src/counter.c -o "$@"

$(BUILD)/paddle-test$(EXEEXT): tests/paddle_test.c src/paddle.c src/paddle.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/paddle_test.c src/paddle.c -o "$@"

$(BUILD)/crossing-test$(EXEEXT): tests/crossing_test.c src/crossing.c src/crossing.h src/move.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/crossing_test.c src/crossing.c -o "$@"

$(BUILD)/tarpit-test$(EXEEXT): tests/tarpit_test.c src/tarpit.c src/tarpit_defense.c src/tarpit.h src/tarpit_defense.h src/move.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/tarpit_test.c src/tarpit.c src/tarpit_defense.c -o "$@"

# Host-only fixture, called by the ANSI parser test below.
$(BUILD)/tarpit-render-fixture$(EXEEXT): tests/tarpit_render_fixture.c $(SOURCES) $(HEADERS) $(BUILD)/counter-levels.h $(BUILD)/bricks-levels.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/tarpit_render_fixture.c $(filter-out src/main.c,$(SOURCES)) -o "$@" $(LDLIBS)

$(BUILD)/bricks-test$(EXEEXT): tests/bricks_test.c src/bricks.c src/bricks.h $(BUILD)/bricks-levels.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/bricks_test.c src/bricks.c -o "$@" $(LDLIBS)

$(BUILD)/remaining-test$(EXEEXT): tests/remaining_test.c src/invaders.c src/rogue.c src/depths.c src/invaders.h src/rogue.h src/depths.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/remaining_test.c src/invaders.c src/rogue.c src/depths.c -o "$@" $(LDLIBS)

$(BUILD)/frame-fixture$(EXEEXT): tests/frame_fixture.c $(SOURCES) $(HEADERS) $(BUILD)/counter-levels.h $(BUILD)/bricks-levels.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/frame_fixture.c $(filter-out src/main.c,$(SOURCES)) -o "$@" $(LDLIBS)

test: $(BUILD)/frame-fixture$(EXEEXT) $(BUILD)/remaining-test$(EXEEXT) $(BUILD)/bricks-test$(EXEEXT) $(BUILD)/tarpit-render-fixture$(EXEEXT) $(BUILD)/tarpit-test$(EXEEXT) $(BUILD)/crossing-test$(EXEEXT) $(BUILD)/counter-test$(EXEEXT) $(BUILD)/paddle-test$(EXEEXT) $(BUILD)/fail2play$(EXEEXT)
	"$(BUILD)/paddle-test$(EXEEXT)"
	"$(BUILD)/counter-test$(EXEEXT)" "$(CATALOG)/levels.solutions"
	"$(BUILD)/crossing-test$(EXEEXT)"
	"$(BUILD)/tarpit-test$(EXEEXT)"
	"$(BUILD)/bricks-test$(EXEEXT)"
	"$(BUILD)/remaining-test$(EXEEXT)"
	$(PYTHON) tests/frame_test.py "$(BUILD)/frame-fixture$(EXEEXT)"
	$(PYTHON) tests/launcher_test.py "$(BUILD)/fail2play$(EXEEXT)"
	$(PYTHON) tests/tarpit_render_test.py "$(BUILD)/tarpit-render-fixture$(EXEEXT)"
	test "$$("$(BUILD)/fail2play$(EXEEXT)" --today)" = packet-paddle
	printf q | "$(BUILD)/fail2play$(EXEEXT)" --game packet-paddle > "$(BUILD)/quit.log"
	grep -q 'ACCESS DENIED - SESSION CLOSED' "$(BUILD)/quit.log"
	for game in the-counter packet-crossing brute-force-bricks port-invaders rogue-access the-depths; do \
	    printf q | "$(BUILD)/fail2play$(EXEEXT)" --game "$$game" > "$(BUILD)/quit.log" && \
	    grep -q 'ACCESS DENIED - SESSION CLOSED' "$(BUILD)/quit.log" || exit 1; done
	printf q | "$(BUILD)/fail2play$(EXEEXT)" --game block-tarpit > "$(BUILD)/quit.log"
	grep -q 'ACCESS DENIED' "$(BUILD)/quit.log"
	test "$$("$(BUILD)/fail2play$(EXEEXT)" --list | wc -l)" -eq 11
	! SSH_CONNECTION=local "$(BUILD)/fail2play$(EXEEXT)" --game packet-paddle >/dev/null 2>&1

clean:
	rm -f "$(BUILD)/frame-fixture$(EXEEXT)" "$(BUILD)/remaining-test$(EXEEXT)" "$(BUILD)/bricks-levels.h" "$(BUILD)/bricks-test$(EXEEXT)" "$(BUILD)/fail2play$(EXEEXT)" "$(BUILD)/paddle-test$(EXEEXT)" "$(BUILD)/quit.log" "$(BUILD)/counter-test$(EXEEXT)" "$(BUILD)/counter-levels.h" "$(BUILD)/crossing-test$(EXEEXT)" "$(BUILD)/tarpit-test$(EXEEXT)" "$(BUILD)/tarpit-render-fixture$(EXEEXT)"

# Run on the Linux development host; neither guest needs Rust.
.PHONY: parity
parity: | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) tests/parity.c src/paddle.c -o "$(BUILD)/parity-c"
	rustc --edition 2021 -O tests/parity.rs -o "$(BUILD)/parity-rust"
	"$(BUILD)/parity-c" > "$(BUILD)/parity-c.csv"
	"$(BUILD)/parity-rust" > "$(BUILD)/parity-rust.csv"
	cmp "$(BUILD)/parity-c.csv" "$(BUILD)/parity-rust.csv"
	wc -l "$(BUILD)/parity-c.csv"
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) tests/crossing_parity.c src/crossing.c -o "$(BUILD)/crossing-parity-c"
	rustc --edition 2021 -O tests/crossing_parity.rs -o "$(BUILD)/crossing-parity-rust"
	"$(BUILD)/crossing-parity-rust" > "$(BUILD)/crossing-rust.csv"
	"$(BUILD)/crossing-parity-c" < "$(BUILD)/crossing-rust.csv" > "$(BUILD)/crossing-c.csv"
	cmp "$(BUILD)/crossing-rust.csv" "$(BUILD)/crossing-c.csv"
	wc -l "$(BUILD)/crossing-c.csv"
	$(PYTHON) tests/gen_tarpit_reference.py ../../src/games/block_tarpit tests/tarpit_reference.rs "$(BUILD)/tarpit-reference.rs"
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) tests/tarpit_parity.c src/tarpit.c src/tarpit_defense.c -o "$(BUILD)/tarpit-parity-c"
	rustc --edition 2021 -O --crate-name tarpit_reference "$(BUILD)/tarpit-reference.rs" -o "$(BUILD)/tarpit-reference"
	"$(BUILD)/tarpit-reference" > "$(BUILD)/tarpit-rust.csv"
	"$(BUILD)/tarpit-parity-c" < "$(BUILD)/tarpit-rust.csv" > "$(BUILD)/tarpit-c.csv"
	cmp "$(BUILD)/tarpit-rust.csv" "$(BUILD)/tarpit-c.csv"
	awk 'END {print NR/2 " Block Tarpit state comparisons"}' "$(BUILD)/tarpit-c.csv"
