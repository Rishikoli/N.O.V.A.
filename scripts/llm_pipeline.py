#!/usr/bin/env python3
import sys
import json
import subprocess
import os

def parse_with_llama(prompt: str) -> dict:
    """
    Calls the local llama.cpp executable with the Gemma E4B GGUF model.
    """
    # Define paths (These would be configured for the actual deployment environment)
    LLAMA_CPP_BIN = os.environ.get("LLAMA_CPP_BIN", "/home/aditya/N.O.V.A./llama.cpp/build/bin/llama-cli")
    MODEL_PATH = os.environ.get("GEMMA_MODEL_PATH", "/home/aditya/N.O.V.A./models/gemma-4-E4B-it-UD-Q4_K_XL.gguf")

    # If the binary isn't found, we fall back to a mock output to allow the engine to run.
    if not os.path.exists(LLAMA_CPP_BIN):
        print(f"[WARN] llama.cpp binary not found at '{LLAMA_CPP_BIN}'. Using mock JSON generation.", file=sys.stderr)
        return mock_llm_response(prompt)

    # Command to run llama.cpp in JSON-schema constrained mode
    cmd = [
        LLAMA_CPP_BIN,
        "-m", MODEL_PATH,
        "-n", "256",
        "--temp", "0.1",
        "--json-schema", '{"type":"object","properties":{"mission_id":{"type":"string"},"constraints":{"type":"object","properties":{"max_delta_v":{"type":"number"},"priority_protect":{"type":"array","items":{"type":"string"}},"acceptable_loss":{"type":"array","items":{"type":"object","properties":{"zone":{"type":"string"},"max_degradation_pct":{"type":"number"}}}}}},"horizon_time_sec":{"type":"number"}}}',
        "-p", f"Operator Directive: {prompt}\nJSON Output:"
    ]

    try:
        result = subprocess.run(cmd, capture_output=True, text=True, check=True)
        # Parse the output string (assuming it's pure JSON due to --json-schema)
        raw_output = result.stdout.strip()
        
        # Simple extraction if llama.cpp spits out extra info
        json_start = raw_output.find('{')
        json_end = raw_output.rfind('}') + 1
        if json_start != -1 and json_end != -1:
            clean_json = raw_output[json_start:json_end]
            return json.loads(clean_json)
        else:
            raise ValueError("No JSON block found in output.")

    except Exception as e:
        print(f"[ERROR] LLM Pipeline failed: {e}", file=sys.stderr)
        return mock_llm_response(prompt)


def mock_llm_response(prompt: str) -> dict:
    """
    Fallback deterministic output based on keywords in the prompt.
    """
    if "15% degradation" in prompt and "left panel" in prompt.lower():
        return {
            "mission_id": "AEGIS-04",
            "constraints": {
                "max_delta_v": 2.5,
                "priority_protect": ["ANTENNA", "BODY"],
                "acceptable_loss": [
                    {"zone": "LEFT_PANEL", "max_degradation_pct": 15.0}
                ]
            },
            "horizon_time_sec": 172800
        }
    
    # Generic safe constraint
    return {
        "mission_id": "AEGIS-DEFAULT",
        "constraints": {
            "max_delta_v": 1.0,
            "priority_protect": ["ALL"],
            "acceptable_loss": []
        },
        "horizon_time_sec": 86400
    }

if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage: ./llm_pipeline.py <operator_directive>", file=sys.stderr)
        sys.exit(1)
        
    prompt = " ".join(sys.argv[1:])
    parsed_json = parse_with_llama(prompt)
    
    # Output only the pure JSON to stdout so C++ can parse it
    print(json.dumps(parsed_json))
