plugins {
    kotlin("jvm") version "2.1.0"
}

group = "org.openmountain"
version = "0.2.0"

repositories {
    mavenCentral()
}

dependencies {
    // Main SDK stays zero-dependency; test dependencies below are test-only.
    testImplementation(kotlin("test"))
    testImplementation("org.json:json:20240303")
}

kotlin {
    jvmToolchain(17)
}

tasks.test {
    useJUnitPlatform()
}
