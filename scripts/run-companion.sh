#!/usr/bin/env bash

set -Eeuo pipefail

ROOT="$HOME/ai-game-studio"
COMPANION="$ROOT/crates/companion"
AI_FILE="$COMPANION/src/ai.rs"

MODEL="${OLLAMA_MODEL:-qwen2.5:0.5b}"
OLLAMA_URL="${OLLAMA_URL:-http://127.0.0.1:11434}"

cd "$ROOT"

echo
echo "================================================="
echo "                 ZIRUKATA"
echo "              AI GAME STUDIO"
echo "================================================="
echo

# -------------------------------------------------
# COMPROBAR ARCHIVOS
# -------------------------------------------------

if [[ ! -f "$AI_FILE" ]]; then
    echo "[ERROR] No existe $AI_FILE"
    exit 1
fi

# -------------------------------------------------
# COMPROBAR OLLAMA
# -------------------------------------------------

echo "[1/5] Comprobando Ollama..."

if ! curl -fsS "$OLLAMA_URL/api/tags" >/dev/null; then
    echo "[ERROR] Ollama no responde en $OLLAMA_URL"
    echo "Arranca Ollama con: ollama serve"
    exit 1
fi

if ! ollama list | awk 'NR>1 {print $1}' | grep -Fxq "$MODEL"; then
    echo "[ERROR] No está instalado el modelo $MODEL"
    echo "Instálalo con: ollama pull $MODEL"
    exit 1
fi

echo "[OK] Ollama disponible."
echo "[OK] Modelo: $MODEL"

# -------------------------------------------------
# CONFIGURAR MODELO
# -------------------------------------------------

export OLLAMA_URL
export OLLAMA_MODEL="$MODEL"

# -------------------------------------------------
# FORMATEAR RUST
# -------------------------------------------------

echo
echo "[2/5] Formateando código Rust..."

cargo fmt --all

# -------------------------------------------------
# COMPILAR
# -------------------------------------------------

echo
echo "[3/5] Comprobando Companion..."

CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
    cargo check -p companion

echo "[OK] Compilación correcta."

# -------------------------------------------------
# COMPROBAR PUERTO
# -------------------------------------------------

echo
echo "[4/5] Comprobando puerto 8080..."

if curl -fsS http://127.0.0.1:8080/api/health >/dev/null 2>&1; then
    echo "[ERROR] Ya hay un servidor respondiendo en el puerto 8080."
    echo "Detén el servidor anterior antes de continuar."
    exit 1
fi

# -------------------------------------------------
# ARRANCAR SERVIDOR
# -------------------------------------------------

echo
echo "[5/5] Arrancando AI Game Studio Companion..."
echo
echo "Modelo IA: $MODEL"
echo "Servidor:  http://127.0.0.1:8080"
echo "API:       http://127.0.0.1:8080/api/health"
echo
echo "Pulsa Ctrl+C para detener el servidor."
echo

exec cargo run -p companion -- serve
