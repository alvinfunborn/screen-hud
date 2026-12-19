from screenhud import box, result


def process(frame):
    step = max(1, max(frame.width, frame.height) // 32)
    points = ((x, y) for y in range(0, frame.height, step)
              for x in range(0, frame.width, step))
    x, y = max(points, key=lambda point: sum(frame.rgb(*point)))
    return result(box(x, y, step, step), ttl_ms=600)
