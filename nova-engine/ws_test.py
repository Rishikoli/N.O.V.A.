import asyncio
import websockets
import json

async def test_ws():
    uri = "ws://localhost:8080/ws"
    try:
        async with websockets.connect(uri) as websocket:
            print("Connected to N.O.V.A. Stream")
            for _ in range(5):
                message = await websocket.recv()
                data = json.loads(message)
                print(f"Tick: {data['tick']} | Pos: {data['pos']} | Status: {data['status']}")
    except Exception as e:
        print(f"WS Test Failed: {e}")

if __name__ == "__main__":
    asyncio.run(test_ws())
