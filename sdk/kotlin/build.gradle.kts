plugins {
    kotlin("jvm") version "2.1.0"
}

group = "org.openmountain"
version = "0.2.0"

repositories {
    mavenCentral()
}

kotlin {
    jvmToolchain(17)
}
