"""Independent UTC calendar for the standalone nightly mutation tests."""

from calendar import timegm
from datetime import date


_SECONDS_PER_DAY = 86_400
_EPOCH_ORDINAL = date(1970, 1, 1).toordinal()


def _utc_seconds(day, clock):
    year, month, day_of_month = map(int, day.split("-"))
    hour, minute, second = map(int, clock.split(":"))
    return timegm((year, month, day_of_month, hour, minute, second))


def _instant(utc_seconds):
    days, seconds = divmod(utc_seconds, _SECONDS_PER_DAY)
    day = date.fromordinal(_EPOCH_ORDINAL + days).isoformat()
    hour, seconds = divmod(seconds, 3600)
    minute, second = divmod(seconds, 60)
    return f"{day}T{hour:02d}:{minute:02d}:{second:02d}Z"


def expected_nights(policy, now):
    """Return nights in date order, with due instants in slot order."""
    first_due = _utc_seconds(policy["first_night"], policy["selection_time"] + ":00")
    observed_at = _utc_seconds(now[:10], now[11:-1])
    slot_offsets = [0, *policy["retry_offsets_minutes"]]
    nights = []
    for first_slot in range(first_due, observed_at + 1, _SECONDS_PER_DAY):
        due = [_instant(first_slot + offset * 60) for offset in slot_offsets]
        deadline = _instant(first_slot + policy["deadline_minutes"] * 60)
        nights.append({"night": due[0][:10], "due": due, "deadline": deadline})
    return nights
