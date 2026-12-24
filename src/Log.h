#pragma once
#include <QString>

namespace Log {
void init(const QString& path);
void info(const QString& msg);
void warn(const QString& msg);
void error(const QString& msg);
}
