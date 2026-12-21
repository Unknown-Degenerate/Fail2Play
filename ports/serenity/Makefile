CC ?= cc
CFLAGS ?= -O2 -g
CPPFLAGS += -Isrc -I$(BUILD)
PYTHON ?= python3
CATALOG = ../../src/games/the_counter
SOURCES = src/main.c src/paddle.c src/counter.c src/crossing.c
HEADERS = src/paddle.h src/counter.h src/crossing.h src/move.h
WARN = -std=c11 -Wall -Wextra -Wpedantic -Werror
BUILD ?= build
EXEEXT ?=

.PHONY: all test clean
all: $(BUILD)/fail2play$(EXEEXT)

$(BUILD):
	mkdir -p "$@"

$(BUILD)/counter-levels.h: $(CATALOG)/levels.txt tests/gen_levels.py | $(BUILD)
	$(PYTHON) tests/gen_levels.py "$<" "$@"

$(BUILD)/fail2play$(EXEEXT): $(SOURCES) $(HEADERS) $(BUILD)/counter-levels.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) $(SOURCES) -o "$@"

$(BUILD)/counter-test$(EXEEXT): tests/counter_test.c src/counter.c src/counter.h src/move.h $(BUILD)/counter-levels.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/counter_test.c src/counter.c -o "$@"

$(BUILD)/paddle-test$(EXEEXT): tests/paddle_test.c src/paddle.c src/paddle.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/paddle_test.c src/paddle.c -o "$@"

$(BUILD)/crossing-test$(EXEEXT): tests/crossing_test.c src/crossing.c src/crossing.h src/move.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/crossing_test.c src/crossing.c -o "$@"

test: $(BUILD)/crossing-test$(EXEEXT) $(BUILD)/counter-test$(EXEEXT) $(BUILD)/paddle-test$(EXEEXT) $(BUILD)/fail2play$(EXEEXT)
	"$(BUILD)/paddle-test$(EXEEXT)"
	"$(BUILD)/counter-test$(EXEEXT)" "$(CATALOG)/levels.solutions"
	"$(BUILD)/crossing-test$(EXEEXT)"
	test "$$("$(BUILD)/fail2play$(EXEEXT)" --today)" = packet-paddle
	printf q | "$(BUILD)/fail2play$(EXEEXT)" --game packet-paddle > "$(BUILD)/quit.log"
	grep -q 'ACCESS DENIED - SESSION CLOSED' "$(BUILD)/quit.log"
	for game in the-counter packet-crossing; do \
	    printf q | "$(BUILD)/fail2play$(EXEEXT)" --game "$$game" > "$(BUILD)/quit.log" && \
	    grep -q 'ACCESS DENIED - SESSION CLOSED' "$(BUILD)/quit.log" || exit 1; done
	test "$$("$(BUILD)/fail2play$(EXEEXT)" --list | wc -l)" -eq 3
	! SSH_CONNECTION=local "$(BUILD)/fail2play$(EXEEXT)" --game packet-paddle >/dev/null 2>&1

clean:
	rm -f "$(BUILD)/fail2play$(EXEEXT)" "$(BUILD)/paddle-test$(EXEEXT)" "$(BUILD)/quit.log" "$(BUILD)/counter-test$(EXEEXT)" "$(BUILD)/counter-levels.h" "$(BUILD)/crossing-test$(EXEEXT)"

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
