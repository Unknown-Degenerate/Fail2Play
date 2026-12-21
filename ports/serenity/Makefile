CC ?= cc
CFLAGS ?= -O2 -g
CPPFLAGS += -Isrc
WARN = -std=c11 -Wall -Wextra -Wpedantic -Werror
BUILD ?= build
EXEEXT ?=

.PHONY: all test clean
all: $(BUILD)/fail2play$(EXEEXT)

$(BUILD):
	mkdir -p "$@"

$(BUILD)/fail2play$(EXEEXT): src/main.c src/paddle.c src/paddle.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) src/main.c src/paddle.c -o "$@"

$(BUILD)/paddle-test$(EXEEXT): tests/paddle_test.c src/paddle.c src/paddle.h | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) $(LDFLAGS) tests/paddle_test.c src/paddle.c -o "$@"

test: $(BUILD)/paddle-test$(EXEEXT) $(BUILD)/fail2play$(EXEEXT)
	"$(BUILD)/paddle-test$(EXEEXT)"
	test "$$("$(BUILD)/fail2play$(EXEEXT)" --today)" = packet-paddle
	printf q | "$(BUILD)/fail2play$(EXEEXT)" --game packet-paddle > "$(BUILD)/quit.log"
	grep -q 'ACCESS DENIED - SESSION CLOSED' "$(BUILD)/quit.log"
	! SSH_CONNECTION=local "$(BUILD)/fail2play$(EXEEXT)" --game packet-paddle >/dev/null 2>&1

clean:
	rm -f "$(BUILD)/fail2play$(EXEEXT)" "$(BUILD)/paddle-test$(EXEEXT)" "$(BUILD)/quit.log"

# Run on the Linux development host; neither guest needs Rust.
.PHONY: parity
parity: | $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARN) tests/parity.c src/paddle.c -o "$(BUILD)/parity-c"
	rustc --edition 2021 -O tests/parity.rs -o "$(BUILD)/parity-rust"
	"$(BUILD)/parity-c" > "$(BUILD)/parity-c.csv"
	"$(BUILD)/parity-rust" > "$(BUILD)/parity-rust.csv"
	cmp "$(BUILD)/parity-c.csv" "$(BUILD)/parity-rust.csv"
	wc -l "$(BUILD)/parity-c.csv"
