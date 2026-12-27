#!/usr/bin/env bash
# ciz.sh <çıktı.png> <en> <boy> <tohum> <istem> [ek sd-cli bayrakları]
K="$HOME/.cache/rowl-cizim"; o=$1 w=$2 h=$3 s=$4 p=$5; shift 5
LD_LIBRARY_PATH="$K/bin" "$K/bin/sd-cli" --diffusion-model "$K/m/klein4b-q8.gguf" --vae "$K/m/flux2-vae.safetensors" --llm "$K/m/qwen3-4b-q6.gguf" \
  --lora-model-dir "$K/lora" --cfg-scale 1.0 --steps 4 --offload-to-cpu --diffusion-fa --vae-tiling -W "$w" -H "$h" -s "$s" -p "$p" -o "$o" "$@" > "$o.log" 2>&1
r=$?
# sd-cli bazen resmi kaydettikten sonra kapanırken çöker; ölçüt kayıt satırıdır.
grep -q "save result image 0.*(success)" "$o.log" && r=0
echo "$(basename "$o") rc=$r $(nvidia-smi --query-gpu=temperature.gpu,power.draw,clocks.gr,memory.used --format=csv,noheader) $(grep -oE 'generate_image completed in [0-9.]+s|total.*[0-9.]+s$' "$o.log" | tail -1)"
sleep 4 # kart soğusun
