from datetime import datetime
from screenhud import result, text


def setup(settings):
    global pattern
    pattern = "%H:%M:%S" if settings["format"] == "24h" else "%I:%M:%S %p"


def process(frame):
    return result(text(datetime.now().strftime(pattern), size=26))
