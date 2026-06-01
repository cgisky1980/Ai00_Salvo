#!/bin/bash
set -e

cd "$(dirname "$0")"

. "$HOME/.cargo/env"

# Start backend in background
cargo run --bin ai00-salvo &
BACKEND_PID=$!

# Start frontend dev server
cd web && npm run dev &
FRONTEND_PID=$!

echo "Ai00_Salvo development servers started:"
echo "  Backend:   http://localhost:8080"
echo "  Frontend:  http://localhost:5173"
echo ""
echo "Press Ctrl+C to stop both servers"

wait $BACKEND_PID
wait $FRONTEND_PID
