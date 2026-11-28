#!/usr/bin/env python3
import sys
import tokenize

path = sys.argv[1]
with open(path, "rb") as handle:
    tokens = list(tokenize.tokenize(handle.readline))
with open(path, "r", encoding="utf-8") as handle:
    lines = handle.readlines()

for token in tokens:
    if token.type != tokenize.STRING:
        continue
    (startRow, startCol), (endRow, endCol) = token.start, token.end
    if startRow == endRow:
        line = lines[startRow - 1]
        lines[startRow - 1] = line[:startCol] + "_" * (endCol - startCol) + line[endCol:]
        continue
    first = lines[startRow - 1]
    lines[startRow - 1] = first[:startCol] + "_" * (len(first.rstrip("\n")) - startCol) + first[len(first.rstrip("\n")):]
    for middle in range(startRow, endRow - 1):
        line = lines[middle]
        lines[middle] = "_" * len(line.rstrip("\n")) + line[len(line.rstrip("\n")):]
    last = lines[endRow - 1]
    lines[endRow - 1] = "_" * endCol + last[endCol:]

sys.stdout.write("".join(lines))
