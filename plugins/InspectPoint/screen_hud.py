from screenhud import event, result, text


def process(frame):
    color = "#%02X%02X%02X" % frame.rgb(frame.width // 2, frame.height // 2)
    return result(text(color), events=[event(frame.sequence, color)], ttl_ms=5000)
