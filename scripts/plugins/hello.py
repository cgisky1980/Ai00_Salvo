#!/usr/bin/env python3
import sys
import platform

def main():
    print(f"Hello from Ai00_Salvo plugin!")
    print(f"Python version: {platform.python_version()}")
    print(f"Platform: {platform.platform()}")
    if len(sys.argv) > 1:
        print(f"Args: {sys.argv[1:]}")
    return 0

if __name__ == "__main__":
    sys.exit(main())
