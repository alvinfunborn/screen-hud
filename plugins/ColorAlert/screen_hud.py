from screenhud import event, result


def setup(settings):
    global last, threshold
    last = None
    threshold = int(settings["threshold"])


def process(frame):
    global last
    average = sum(frame.rgb(frame.width // 2, frame.height // 2)) / 3
    bright = average >= threshold
    if last == bright:
        return None
    last = bright
    return result(events=[event(frame.sequence, "Light" if bright else "Dark")])
